! R3 translates itself to the same bytes, and the programs in tests/r3 correctly. The usual rustc builds R2 too, and that one has to translate
! R3 to the same. On x86-64, or on the processor in ARCH
program stage_3_slow
  use fortseed_language, only: needs
  use fortseed_tools, only: build, newline, next_processor, number_text, output_line, processor, run
  use rust_programs, only: names_of_programs, test_program
  implicit none
  character(len=:), allocatable :: names, name, made, emulator
  integer :: length, count

  do while (next_processor())
    if (processor == 'riscv64') cycle                ! R3 does not know it yet
    call run('sh bootstrap.sh '//processor//' r3')
    if (needs('rustc')) then
      call run('rustc -O -A warnings -o build/host-r2 r2.rs')
      call run('cat r3/main.rs $(ls r3/*.rs | grep -v "r3/main.rs\|r3/host.rs" | LC_ALL=C sort) | build/host-r2 | cmp - '// &
               build//'/r3-by-r2.a2')
    end if
    made = 'build/made'
    if (processor /= 'x86_64') made = 'build/made-'//processor
    emulator = output_line('test "$(uname -m | sed s/arm64/aarch64/)" = '//processor//' && echo || echo qemu-'//processor)
    names = names_of_programs()
    call run('sh bootstrap.sh '//processor//' test-programs')
    count = 0
    do while (len(names) > 0)
      length = index(names, newline)
      name = names(:length - 1)
      call test_program(name, emulator//' '//made//'/tests/'//name//'/program')
      names = names(length + 1:)
      count = count + 1
    end do
    write (*, '(a)') 'R3 translates itself to the same bytes and '//number_text(count)//' programs correctly on '//processor
  end do
end program stage_3_slow
