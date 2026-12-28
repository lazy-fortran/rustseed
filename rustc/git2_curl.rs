// Stands for the crate git2-curl, which needs OpenSSL: this cargo builds from downloaded files and never opens a connection
pub unsafe fn register(_: curl::easy::Easy) {}
