! The programs in tests/r3. Those that end with a panic begin with stopped_. NAME.expected comes from the official rustc
module rust_programs
  use fortseed_tools, only: fail, newline, number_text, output_of, read_file
  implicit none
  private
  public :: names_of_programs, test_program

contains

  function names_of_programs() result(names)
    character(len=:), allocatable :: names

    names = output_of("ls tests/r3/*.rs | sed 's,.*/,,; s,[.]rs$,,'")
    if (index(names, newline) == 0) call fail('no test programs')
  end function names_of_programs

  subroutine test_program(name, command)
    character(len=*), intent(in) :: name, command
    character(len=:), allocatable :: output, expected
    integer :: status, wanted

    wanted = merge(134, 0, index(name, 'stopped_') == 1)
    output = output_of('ulimit -c 0; timeout 100 '//command//' 2> /dev/null < /dev/null', status)
    expected = read_file('tests/r3/'//name//'.expected')
    if (len(output) /= len(expected) .or. output /= expected) call fail(name//': other output', output)
    if (status /= wanted) call fail(name//': status '//number_text(status)//' instead of '//number_text(wanted))
  end subroutine test_program
end module rust_programs
