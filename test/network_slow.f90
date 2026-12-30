! The library network, by which cargo reaches crates.io: signatures of the word message by OpenSSL, each with its key, and the answers of a server
! on this computer. The variables CARGO and RUSTC may name others than the usual ones
program network_slow
  use fortseed_language, only: needs
  use fortseed_tools, only: output_line, run, runs, variable
  implicit none
  character(len=*), parameter :: n = 'build/network'
  character(len=:), allocatable :: here, options

  if (.not. needs(variable('CARGO', 'cargo'))) stop
  if (.not. needs('openssl')) stop
  here = output_line('pwd')
  call run('sh bootstrap.sh packages')
  call run('rm -rf '//n//'/signatures && mkdir -p '//n//'/signatures && printf message > '//n//'/signatures/message')
  call sign('p256', '256')
  call sign('p256', '384')
  call sign('p384', '384')
  call sign('p384', '256')
  call sign('rsa2048', '256')
  call sign('rsa3072', '384')
  call sign('rsa4096', '512')
  call sign('pss2048', '256')
  call sign('pss2049', '256')
  call sign('pss3072', '384')
  call sign('pss4096', '512')
  options = ' --config '//n//'/config.toml --offline --release --manifest-path network/Cargo.toml --target-dir '//n//'/target'
  call run('SIGNATURES='//here//'/'//n//'/signatures '//variable('CARGO', 'cargo')//' test'//options)
  call run(variable('CARGO', 'cargo')//' build'//options)

contains

  ! NAME is the curve or the kind and length of an RSA key, pss the same key with another way to sign
  subroutine sign(name, sha)
    character(len=*), intent(in) :: name, sha
    character(len=:), allocatable :: kind, length, key, folder, result

    kind = name(:len(name) - verify(reversed(name), '0123456789') + 1)
    length = name(len(kind) + 1:)
    folder = n//'/signatures/'
    result = folder//name//'-'//sha
    if (kind == 'p') then
      key = folder//name//'.pem'
      if (.not. runs('test -f '//key)) &
        call run('openssl genpkey -out '//key//' -algorithm EC -pkeyopt ec_paramgen_curve:P-'//length)
      call run('openssl pkey -in '//key//' -pubout -outform DER | tail -c '//trim(merge('65', '97', length == '256'))//' > '//result//'.key')
      call run('openssl dgst -sha'//sha//' -sign '//key//' -out '//result//'.signature '//folder//'message')
    else
      key = folder//'rsa'//length//'.pem'
      if (.not. runs('test -f '//key)) &
        call run('openssl genpkey -out '//key//' -algorithm RSA -pkeyopt rsa_keygen_bits:'//length)
      call run('openssl rsa -in '//key//' -RSAPublicKey_out -outform DER > '//result//'.key')
      if (kind == 'pss') then
        call run('openssl dgst -sha'//sha//' -sign '//key//' -sigopt rsa_padding_mode:pss -sigopt rsa_pss_saltlen:digest -out '// &
                 result//'.signature '//folder//'message')
      else
        call run('openssl dgst -sha'//sha//' -sign '//key//' -out '//result//'.signature '//folder//'message')
      end if
    end if
  end subroutine sign

  function reversed(text) result(other)
    character(len=*), intent(in) :: text
    character(len=len(text)) :: other
    integer :: i

    do i = 1, len(text)
      other(i:i) = text(len(text) + 1 - i:len(text) + 1 - i)
    end do
  end function reversed
end program network_slow
