! R1 and R2. The usual rustc builds R2 too, and both have to write the same
program stage_2
  use fortseed_language, only: needs, test_stage
  use fortseed_tools, only: next_processor, run
  implicit none
  character(len=:), allocatable :: usual

  usual = ''
  if (needs('rustc')) then
    call run('mkdir -p build && rustc -O -A warnings -o build/host-r2 r2.rs')
    usual = 'build/host-r2'
  end if
  do while (next_processor())
    call test_stage('r1', 'r2', 'r2.rs', 'rs', usual)
  end do
end program stage_2
