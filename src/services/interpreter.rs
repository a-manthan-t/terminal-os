use alloc::{
    collections::btree_map::BTreeMap,
    format,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};
use embassy_executor::{Spawner, task};
use embassy_futures::select::{Either, select};
use embassy_sync::{channel::Channel, signal::Signal};
use embassy_time::{Instant, Timer};
use ratatui::widgets::List;
use rune::{
    Context, ContextError, Diagnostics, Module, Source, Sources, Vm, modules, prepare,
    runtime::RuntimeContext, sync::Arc as RuneArc,
};

use crate::{
    drivers::{
        file_system::{self, FileContents, FileName},
        gpio,
        io::{self, UART_WAKER},
    },
    services::{
        render::RENDER_CHANNEL,
        tui::{InterpreterCommand, RenderCommand, View},
    },
    system::null_lock::{NullLock, RawNullLock},
};

rune::static_env!(); // Environment for the interpreter for no_std contexts.

// Rune needs critical section to function, but since everything is on
// a single core w/out an ISR these can all be noops.
struct CriticalSectionImpl;
critical_section::set_impl!(CriticalSectionImpl);

unsafe impl critical_section::Impl for CriticalSectionImpl {
    unsafe fn acquire() -> critical_section::RawRestoreState {}
    unsafe fn release(_restore_state: critical_section::RawRestoreState) {}
}

/// For running scripts on the interpreter.
pub static INTERPRETER_CHANNEL: Channel<RawNullLock, InterpreterCommand, 64> = Channel::new();

pub type Output = Arc<NullLock<String>>;
type KillSignal = Arc<Signal<RawNullLock, ()>>;

static PROCESSES: NullLock<BTreeMap<FileName, (Output, KillSignal)>> =
    NullLock::new(BTreeMap::new());

/// List running scripts.
pub fn list<'a>() -> List<'a> {
    PROCESSES
        .lock()
        .keys()
        .map(FileName::get)
        .map(str::to_string)
        .collect()
}

/// Write to terminal output.
fn push_output(file: &str, out: &str) {
    if let Some(output) = PROCESSES.lock().get(&FileName::new(file)) {
        output.0.lock().push_str(out);
    }
    RENDER_CHANNEL.try_send(RenderCommand::StatusUpdate).ok();
}

/// Manage and dispatch user run processes.
#[task]
pub async fn interpreter(spawner: Spawner) -> ! {
    // We do need to panic if the environment can't be made, so unwrap is fine.
    let (context, runtime) = make_env().unwrap();
    let processes = || PROCESSES.lock();
    let switch_view = |to| RENDER_CHANNEL.send(RenderCommand::SwitchView(to));

    loop {
        match INTERPRETER_CHANNEL.receive().await {
            InterpreterCommand::Run(file) => {
                if PROCESSES.lock().contains_key(&file) {
                    // Checked contains key so get is guaranteed to not be None.
                    let output = processes().get(&file).unwrap().0.clone();
                    switch_view(View::Terminal(output)).await;
                    continue;
                }

                let output = Arc::new(NullLock::new(String::new()));
                let sig = Arc::new(Signal::new());
                processes().insert(file.clone(), (output.clone(), sig.clone()));

                let source = file_system::read(&file).unwrap();
                match prepare_source(&context, runtime.clone(), source.get()) {
                    Ok(vm) => match run_script(vm, file, sig) {
                        Ok(script) => spawner.spawn(script),
                        Err(err) => output.lock().push_str(&err.to_string()),
                    },
                    Err(err) => output.lock().push_str(&err),
                }

                switch_view(View::Terminal(output)).await;
            }
            InterpreterCommand::Kill(n) => {
                if let Some(file) = processes().keys().nth(n).cloned() {
                    let mut running = processes();
                    // Unwrap is fine since we just verified the file exists.
                    running.get_mut(&file).unwrap().1.signal(());
                    running.remove(&file);
                };

                switch_view(View::FileManager).await;
            }
            InterpreterCommand::SendOutput(n) => {
                let process = processes().values().nth(n).cloned();
                let Some((output, _)) = process else { continue };
                switch_view(View::Terminal(output)).await;
            }
        }
    }
}

/// Run a task on the Rune VM.
#[task(pool_size = 128)]
async fn run_script(mut vm: Vm, file: FileName, kill: KillSignal) {
    match select(vm.async_call(["main"], (file.get(),)), kill.wait()).await {
        Either::First(Ok(result)) => push_output(file.get(), &format!("\nExited: {:#?}", result)),
        Either::First(Err(err)) => push_output(file.get(), &err.to_string()),
        _ => (),
    }
}

/// Prepare source code for execution with given environment settings.
fn prepare_source(
    context: &Context,
    runtime: RuneArc<RuntimeContext>,
    code: &str,
) -> Result<Vm, String> {
    let mut sources = Sources::new();
    sources
        .insert(Source::memory(code).map_err(|it| it.to_string())?)
        .map_err(|it| it.to_string())?;
    let mut diagnostics = Diagnostics::new();

    match prepare(&mut sources)
        .with_context(context)
        .with_diagnostics(&mut diagnostics)
        .build()
    {
        Ok(unit) => Ok(Vm::new(
            runtime,
            RuneArc::try_new(unit).map_err(|it| it.to_string())?,
        )),
        Err(_) => Err(format!("{:#?}", diagnostics)),
    }
}

/// Create the environment for Rune to run in.
fn make_env() -> Result<(Context, RuneArc<RuntimeContext>), ContextError> {
    let mut context = Context::new();
    let (file_module, io_module, time_module) = create_os_modules()?;
    let gpio_module = create_gpio_module()?;

    context.install(modules::iter::module()?)?;
    context.install(modules::core::module()?)?;
    context.install(modules::cmp::module()?)?;
    context.install(modules::any::module()?)?;
    context.install(modules::clone::module()?)?;
    context.install(modules::num::module()?)?;
    context.install(modules::hash::module()?)?;

    context.install(modules::string::module()?)?;
    context.install(modules::bytes::module()?)?;

    context.install(modules::collections::module()?)?;

    context.install(modules::char::module()?)?;
    context.install(modules::f64::module()?)?;
    context.install(modules::f64::consts::module()?)?;
    context.install(modules::tuple::module()?)?;
    context.install(modules::fmt::module()?)?;
    context.install(modules::future::module()?)?;
    context.install(modules::i64::module()?)?;
    context.install(modules::u64::module()?)?;
    context.install(modules::macros::module()?)?;
    context.install(modules::macros::builtin::module()?)?;
    context.install(modules::mem::module()?)?;
    context.install(modules::object::module()?)?;
    context.install(modules::ops::module()?)?;
    context.install(modules::ops::generator::module()?)?;
    context.install(modules::option::module()?)?;
    context.install(modules::result::module()?)?;
    context.install(modules::stream::module()?)?;
    context.install(modules::vec::module()?)?;
    context.install(modules::slice::module()?)?;

    context.install(file_module)?;
    context.install(io_module)?;
    context.install(time_module)?;
    context.install(gpio_module)?;

    let runtime = RuneArc::try_new(context.runtime()?)?;
    Ok((context, runtime))
}

/// Create modules to interact with the OS.
fn create_os_modules() -> Result<(Module, Module, Module), ContextError> {
    let mut file_module = Module::with_item(["file"])?;
    let mut io_module = Module::with_item(["io"])?;
    let mut time_module = Module::with_item(["time"])?;

    file_module
        .function("exists", |name: &str| -> bool {
            file_system::exists(&FileName::new(name))
        })
        .build()?;
    file_module
        .function("read", |name: &str| -> Option<String> {
            file_system::read(&FileName::new(name)).map(|c| c.get().to_string())
        })
        .build()?;
    file_module
        .function("write", |name: &str, contents: &str| {
            file_system::write(FileName::new(name), FileContents::new(contents))
        })
        .build()?;
    file_module
        .function("delete", |name: &str| {
            file_system::delete(&FileName::new(name))
        })
        .build()?;
    file_module
        .function("list", || -> Vec<String> { file_system::ls() })
        .build()?;
    file_module
        .function("rename", |from: &str, to: &str| {
            file_system::rename(FileName::new(from), FileName::new(to))
        })
        .build()?;

    io_module
        .function("read_char", async || {
            let io_waker = UART_WAKER.lock().clone();
            let c = io::read_char().await;
            if let Some(waker) = io_waker {
                UART_WAKER.lock().replace(waker);
            }
            c
        })
        .build()?;
    io_module
        .function("read_str", async |until: char| {
            let io_waker = UART_WAKER.lock().clone();
            let string = io::read_str(until).await;
            if let Some(waker) = io_waker {
                UART_WAKER.lock().replace(waker);
            }
            string
        })
        .build()?;
    io_module
        .function("read_line", async || {
            let io_waker = UART_WAKER.lock().clone();
            let line = io::read_line().await;
            if let Some(waker) = io_waker {
                UART_WAKER.lock().replace(waker);
            }
            line
        })
        .build()?;
    io_module
        .function("read", async |f: String, until: char| {
            let mut str = String::new();
            let io_waker = UART_WAKER.lock().clone();
            loop {
                let char = io::read_char().await;
                if char == until {
                    push_output(&f, "\n");
                    if let Some(waker) = io_waker {
                        UART_WAKER.lock().replace(waker);
                    }
                    break;
                } else {
                    push_output(&f, &char.to_string());
                    str.push(char);
                }
            }
            str
        })
        .build()?;
    io_module
        .function("readln", async |f: String| {
            let mut str = String::new();
            let io_waker = UART_WAKER.lock().clone();
            loop {
                let char = io::read_char().await;
                if char == '\r' {
                    push_output(&f, "\n");
                    if let Some(waker) = io_waker {
                        UART_WAKER.lock().replace(waker);
                    }
                    break;
                } else {
                    push_output(&f, &char.to_string());
                    str.push(char);
                }
            }
            str
        })
        .build()?;
    io_module.function("print", push_output).build()?;
    io_module
        .function("println", |f: &str, o: &str| {
            push_output(f, &format!("{o}\n"))
        })
        .build()?;

    time_module
        .function("sleep_us", async |n: i64| {
            Timer::after_micros(n as u64).await;
        })
        .build()?;
    time_module
        .function("sleep_ms", async |n: i64| {
            Timer::after_millis(n as u64).await;
        })
        .build()?;
    time_module
        .function("sleep_s", async |n: i64| {
            Timer::after_secs(n as u64).await;
        })
        .build()?;

    time_module
        .function("now_us", || Instant::now().as_micros() as i64)
        .build()?;
    time_module
        .function("now_ms", || Instant::now().as_millis() as i64)
        .build()?;
    time_module
        .function("now_s", || Instant::now().as_secs() as i64)
        .build()?;

    Ok((file_module, io_module, time_module))
}

/// Create module to interact with hardware.
fn create_gpio_module() -> Result<Module, ContextError> {
    let mut gpio_module = Module::with_item(["gpio"])?;
    gpio_module.constant("Zero", 0).build()?;
    gpio_module.constant("One", 1).build()?;
    gpio_module.constant("Four", 4).build()?;
    gpio_module.constant("Five", 5).build()?;
    gpio_module.constant("Six", 6).build()?;
    gpio_module.constant("Seven", 7).build()?;
    gpio_module.constant("Eight", 8).build()?;
    gpio_module.constant("Nine", 9).build()?;
    gpio_module.constant("Ten", 10).build()?;
    gpio_module.constant("Eleven", 11).build()?;
    gpio_module.constant("Twelve", 12).build()?;
    gpio_module.constant("Thirteen", 13).build()?;
    gpio_module.constant("Sixteen", 16).build()?;
    gpio_module.constant("Seventeen", 17).build()?;
    gpio_module.constant("Eighteen", 18).build()?;
    gpio_module.constant("Nineteen", 19).build()?;
    gpio_module.constant("Twenty", 20).build()?;
    gpio_module.constant("TwentyOne", 21).build()?;
    gpio_module.constant("TwentyTwo", 22).build()?;
    gpio_module.constant("TwentyThree", 23).build()?;
    gpio_module.constant("TwentyFour", 24).build()?;
    gpio_module.constant("TwentyFive", 25).build()?;
    gpio_module.constant("TwentySix", 26).build()?;
    gpio_module.constant("TwentySeven", 27).build()?;

    gpio_module.constant("Led", 29).build()?;
    gpio_module.constant("Low", true).build()?;
    gpio_module.constant("High", false).build()?;
    gpio_module.constant("Input", false).build()?;
    gpio_module.constant("Output", true).build()?;
    gpio_module.constant("None", 0).build()?;
    gpio_module.constant("Down", 1).build()?;
    gpio_module.constant("Up", 2).build()?;

    gpio_module.function("set", gpio::set).build()?;
    gpio_module.function("pull", gpio::pull).build()?;
    gpio_module.function("read", gpio::is_low).build()?;
    gpio_module.function("write", gpio::write).build()?;
    Ok(gpio_module)
}
