! rustc and cargo from the seed: every kind of instruction in the assembler, the programs in tests/r3, a procedural macro, which rustc loads as
! a library, and a package with a program, a library, a feature and a program of its own for the build
program rustc_slow
  use fortseed_tools, only: newline, number_text, output_line, output_of, run
  use rust_programs, only: names_of_programs, test_program
  implicit none
  character(len=:), allocatable :: names, name, made, work
  integer :: length, count

  call run('sh bootstrap.sh cargo')
  made = output_line('realpath build/made')
  work = made//'/2/tests'
  call run('mkdir -p '//work//'/home')

  ! The expected bytes agree with those of the GNU assembler, apart from its short jumps
  call run(made//'/assembler/program -o '//work//'/all.o < tests/assembler/all.s')
  call run('od -An -v -tx1 '//work//'/all.o | cmp - tests/assembler/all.expected')

  names = names_of_programs()
  count = 0
  do while (len(names) > 0)
    length = index(names, newline)
    name = names(:length - 1)
    call run(made//'/2/bin/rustc tests/r3/'//name//'.rs --edition 2024 -O -A warnings -o '//work//'/'//name)
    call test_program(name, work//'/'//name)
    names = names(length + 1:)
    count = count + 1
  end do

  call run(made//'/2/bin/rustc tests/macro/counted.rs --edition 2018 --crate-type proc-macro -o '//work//'/libcounted.so')
  call run(made//'/2/bin/rustc tests/macro/main.rs --edition 2018 -A warnings --extern counted='//work//'/libcounted.so -o '//work//'/macro')
  call run(work//'/macro | cmp - tests/macro/main.expected')
  call run('env CARGO_HOME='//work//'/home RUSTC='//made//'/2/bin/rustc '//made//'/2/bin/cargo run -q --release --offline '// &
           '--manifest-path tests/cargo/Cargo.toml --target-dir '//work//'/cargo | cmp - tests/cargo/expected')
  write (*, '(a)') 'rustc and cargo from the seed translate '//number_text(count)//' programs, a macro and a package correctly'
end program rustc_slow
