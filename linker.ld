ENTRY(_start)

SECTIONS {
    /* Space above is treated as stack space. */
    . = 0x80000;                         /* Put code where the Pi starts executing. */

    .text.boot : { *(.text.boot) }       /* Startup code */
    .text : { *(.text) }                 /* Rest of code */

    .rodata : { *(.rodata .rodata.*) }   /* Constants */
    .data : { *(.data .data.*) }         /* Global variables */

    . = ALIGN(0x8);                      /* Start bss at a multiple of 8 bytes. */
    __bss_start = .;                     /* Mark start of bss. */
    .bss : { *(.bss*) }                  /* Zero initialised global variables. */
    . = ALIGN(0x8);
    __bss_end = .;                       /* Mark end of bss. */
    __heap = .;                          /* Mark start of heap space. */

    /DISCARD/ : {
        *(.eh_frame)
        *(.eh_frame_hdr)
    }
}
