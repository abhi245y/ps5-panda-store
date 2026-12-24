/* One flat image: the loader copies it, relocates it and makes it all RWX. */
PHDRS { all PT_LOAD FLAGS(7); dynamic PT_DYNAMIC FLAGS(6); }
SECTIONS {
 . = 0;
 .text : { *(.text .text.*) } :all
 .rodata : { *(.rodata .rodata.*) } :all
 .gcc_except_table : { *(.gcc_except_table .gcc_except_table.*) } :all
 .eh_frame_hdr : { __eh_frame_hdr_start = .; KEEP(*(.eh_frame_hdr)) __eh_frame_hdr_end = .; } :all
 .eh_frame : { __eh_frame_start = .; KEEP(*(.eh_frame)) __eh_frame_end = .; } :all
 . = ALIGN(0x4000);
 .data : { *(.data .data.*) *(.got .got.plt) } :all
 .init_array : { *(.init_array .init_array.* .ctors) } :all
 .dynamic : { *(.dynamic) } :all :dynamic
 .dynsym : { *(.dynsym) } :all
 .dynstr : { *(.dynstr) } :all
 .hash : { *(.hash .gnu.hash) } :all
 .gnu.version : { *(.gnu.version) } :all
 .gnu.version_d : { *(.gnu.version_d) } :all
 .gnu.version_r : { *(.gnu.version_r) } :all
 .rela.dyn : { *(.rela .rela.*) } :all
 .bss : { *(.bss .bss.* COMMON) } :all
 /DISCARD/ : { *(.comment) *(.note*) }
}
