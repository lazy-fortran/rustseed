// Connections
use crate::*;

macro_rules! plain {
    ($($number:literal $name:ident($($argument:ident),*);)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name($($argument: usize),*) -> isize {
            call($number, &[$($argument),*])
        }
    )*};
}
plain! {
    41 socket(family, kind, protocol);
    53 socketpair(family, kind, protocol, to);
    42 connect(socket, address, size);
    49 bind(socket, address, size);
    50 listen(socket, count);
    288 accept4(socket, address, size, flags);
    51 getsockname(socket, address, size);
    52 getpeername(socket, address, size);
    54 setsockopt(socket, level, name, value, size);
    55 getsockopt(socket, level, name, value, size);
    48 shutdown(socket, what);
    44 sendto(socket, from, size, flags, address, address_size);
    45 recvfrom(socket, to, size, flags, address, address_size);
    46 sendmsg(socket, message, flags);
    47 recvmsg(socket, message, flags);
}

#[no_mangle]
pub unsafe extern "C" fn send(socket: usize, from: usize, size: usize, flags: usize) -> isize {
    sendto(socket, from, size, flags, 0, 0)
}
#[no_mangle]
pub unsafe extern "C" fn recv(socket: usize, to: usize, size: usize, flags: usize) -> isize {
    recvfrom(socket, to, size, flags, 0, 0)
}
