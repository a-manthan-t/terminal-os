# Terminal OS

A cooperatively scheduled, terminal based operating system for the Raspberry Pi Zero 2W (ARM Cortex A53) designed for easy, deterministic, and performant hardware management.

## Preview

The GIF below shows the OS playing a game of Tic Tac Toe with the user (the final position is saved to a file) whilst simultaneously singing "Jingle Bells" in the background and displaying live RAM usage and uptime.

<p align="center">
  <img src="./tos_demo.gif" height=400 alt="demo">
</p>

## Contents

1. [Features](#features)
2. [How it Works](#how-it-works)
3. [Installation and Usage Guide](#installation-and-usage-guide)
4. [Hardware Limitations](#hardware-limitations)
5. [Sample Programs Running on the OS](#sample-programs-running-on-the-os)

## Features

- Air-gapped by default, with communication done over serial (UART) from a host computer.
- Rapid development and deployment using scripts in the [Rune](https://rune-rs.github.io) programming language (embedded into the OS).
- Provides custom modules integrating OS services (timer, file system, IO) and hardware pins (GPIO), allowing high levels of customisation (motors, LEDs, and even WiFi or storage modules could be connected).
- A RAM-only file system with easy script loading from the host.
- Extremely low resource consumption (including the Rune interpreter the kernel size and idle RAM usage are both around 2 MB, excluding it the size is `< 160 kB` with a RAM usage `< 350 kB` (depending on terminal window size)).
- Beautiful and easy to use interface.

## How it Works

Upon booting, all four cores on the Pi Zero 2W's chip start executing the boot section of the OS's code, which is written in assembly. Since it only needs one, it first checks the current core id and goes into an infinite sleep if the code is not running on the main core. Otherwise the stack pointer is set up, global variables are initialised to 0, and finally the Rust code is called.

After initialising UART for communication with the user and configuring hardware interrupts for the timer and UART input, the scheduler is set up. This involves spawning the interface (which in turn spawns status monitoring, input and rendering tasks) and interpreter (which may spawn tasks for user scripts) tasks before entering a polling loop: the tasks are polled and the OS goes to sleep to conserve energy if all have suspended their execution until an interrupt occurs.

Instead of using a traditional interrupt handler and vector tables (increasing the complexity of the OS and introducing the risk of tasks deadlocking themselves), all interrupts are ignored and simply wake up the CPU causing the scheduler loop to run again and relevant tasks to continue their execution.

Normally, only the input task is permitted to handle user input which prevents conflicts over the use of hardware resources. However in certain cases (like the provided `readln` function for user scripts) a task can temporarily borrow access to the input as long as it returns control back to the input task afterwards. Care needs to be taken to not have multiple user scripts attempting to borrow control simultaneously.

## Installation and Usage Guide

Tested on the 2024 version of the Rust compiler using the `aarch64-unknown-none` target and `llvm-tools`:

```bash
rustup target add aarch64-unknown-none
rustup component add llvm-tools
```

Compile and test with:

```bash
cargo install cargo-binutils
cargo objcopy --target aarch64-unknown-none --release -- -O binary kernel8.img
qemu-system-aarch64 -M raspi3b -display none -serial null -serial stdio -kernel target/aarch-unknown-none/[release / debug]/tos [-s -S]
```

The `-s` flag turns on `gdb` and `-S` freezes CPU at startup. Connect with:

```bash
lldb target/aarch-unknown-none/[release / debug]/tos
gdb-remote 1234
# stepi, etc.
```

For more debugging:

```bash
cargo objdump --release -- -dh > dump.txt
```

This OS cannot be run on a physical device yet (see the next section) but were it possible to do so:

For use on the Pi, download `bcm2710-rpi-zero-2-w.dtb`, `fixup_cd.dat`, `bootcode.bin` and `start_cd.elf` from Raspberry Pi's [firmware repository](https://github.com/raspberrypi/firmware) and install along with `kernel8.img` and `config.txt` from here on an SD card. Connect a USB to TTL converter to pins 14 (TX), 15 (RX), and ground on the Raspberry Pi and the host computer.

A serial device (e.g. `/dev/ttyUSB0` on Linux) should appear - connect in the terminal using a command line tool like `screen`:

```bash
screen /dev/ttyUSB0 115200
```

You can also use the `cat` tool for dumping or reading text to and from the OS!

## Hardware Limitations

This project integrates [Embassy](https://embassy.dev) (an asynchronous runtime) for cooperative scheduling. Embassy makes use of atomic operations to prevent race conditions between tasks. The Raspberry Pi's chip boots without the MMU enabled which it requires for atomic operations to be executed, so the OS crashes as soon as it tries to spawn a task (e.g., the interface service). Further work could be done to either make use of the MMU or write a custom asynchronous runtime to remove Embassy from the project.

## Sample Programs Running on the OS

In the preview we saw the OS singing "Jingle Bells" and Tic Tac Toe with the user. The programs below are the Rune scripts the OS was running, showcasing both the layout of a typical user program and the easy to use modules (file IO, terminal output, timer, and hardware module) provided.

First is the Christmassy tune:

```rust
const JINGLE_BELLS = [
    ("Jin", 10), ("gle ", 10), ("bells,", 20), ("\n", 0),
    ("Jin", 10), ("gle ", 10), ("bells,", 20), ("\n", 0),
    ("Jin", 10), ("gle ", 10), ("all ", 20), ("the ", 5), ("way!", 20), ("\n", 0),
    ("Oh ", 10), ("what ", 10), ("fun,", 20), ("\n", 0),
    ("It ", 5), ("is ", 5), ("to ", 10), ("ride,", 20), ("\n", 0),
    ("In ", 5), ("a ", 5), ("one " , 10), ("horse ", 10), ("o", 10), ("pen ", 10), ("sleigh!", 20), ("\n", 0),
];

pub async fn main(stdout) {
    let led = gpio::Led;
    io::println(stdout, `Preparing for Christmas on pin ${led}...`);
    gpio::set(led, gpio::Output); // The LED would flash if we could use a physical board.
    io::println(stdout, "Here we go!\n");

    loop {
        for (syllable, delay) in JINGLE_BELLS {
            io::print(stdout, syllable);

            gpio::write(led, gpio::Low); // On board LED flashes when set to low.
            time::sleep_ms(delay * 20).await; // Remember to await when you sleep!
            gpio::write(led, gpio::High);
            time::sleep_ms(50).await;
        }

        io::println(stdout, "\nEncore!! (but in 2 seconds we're tired...)\n");
        time::sleep_s(2).await;
    }
}
```

And then the Tic Tac Toe game:

```rust
enum Square {
    Empty,
    Circle,
    Cross,
}

fn to_str(grid) {
    let str = "";
    for row in grid {
        for square in row {
            let letter = match square {
                Square::Empty => " ",
                Square::Circle => "O",
                Square::Cross => "X",
            };
            str += ` ${letter} `;
        }
        str += "\n";
    }
    str
}

fn game_over(grid) {
    if grid[0][0] == grid[0][1] && grid[0][1] == grid[0][2] && grid[0][0] != Square::Empty
    || grid[1][0] == grid[1][1] && grid[1][1] == grid[1][2] && grid[1][0] != Square::Empty
    || grid[2][0] == grid[2][1] && grid[2][1] == grid[2][2] && grid[2][0] != Square::Empty
    || grid[0][0] == grid[1][0] && grid[1][0] == grid[2][0] && grid[0][0] != Square::Empty
    || grid[0][1] == grid[1][1] && grid[1][1] == grid[2][1] && grid[0][1] != Square::Empty
    || grid[0][2] == grid[1][2] && grid[1][2] == grid[2][2] && grid[0][2] != Square::Empty
    || grid[0][0] == grid[1][1] && grid[1][1] == grid[2][2] && grid[0][0] != Square::Empty
    || grid[2][0] == grid[1][1] && grid[1][1] == grid[0][2] && grid[2][0] != Square::Empty {
        return true;
    }
    
    for row in grid {
        for square in row {
            if square == Square::Empty {
                return false;
            }
        }
    }

    return true;
}

fn play_move(grid) {
    for i in 0..3 {
        for j in 0..3 {
            if grid[i][j] == Square::Empty {
                grid[i][j] = Square::Cross;
                return;
            }
        }
    }
}

pub async fn main(stdout) {
    let grid = [
        [Square::Empty, Square::Empty, Square::Empty],
        [Square::Empty, Square::Empty, Square::Empty],
        [Square::Empty, Square::Empty, Square::Empty]
    ];

    while !game_over(grid) {
        io::print(
            stdout,
            "Choose a square ('[row from 1-3] [column from 1-3]') to play in: "
        );
        // Await user input too! Also need to clone stdout when giving to the custom io::read or io::readln.
        let input = io::readln(stdout.clone()).await.split(" ");
        let row = std::i64::parse(input.next().unwrap_or("")).unwrap_or(0);
        let column = std::i64::parse(input.next().unwrap_or("")).unwrap_or(0);

        // We should use sleeps before successive user inputs to allow the user
        // to scroll down since the interpreter will capture all keypresses.
        if row < 1 || row > 3 || column < 1 || column > 3 {
            time::sleep_s(1).await;
            continue;
        }
        
        if grid[row - 1][column - 1]  != Square::Empty {
            io::println(stdout, "That square is already taken!");
            time::sleep_s(1).await;
            continue;
        }
        
        grid[row - 1][column - 1] = Square::Circle;
        
        io::println(stdout, "\nHmm lets see...");
        time::sleep_s(2).await;

        if game_over(grid) {
            io::println(stdout, "Oh no I lost!");
            break;
        }
        
        io::println(stdout, "Ok, I'll play here:");
        play_move(grid);
        io::println(stdout, to_str(grid));
    }

    io::println(stdout, "The game is over! I'll save the final board to a file...");
    file::write("tictactoe.txt", to_str(grid));
    io::println(stdout, "Done!");
}
```
