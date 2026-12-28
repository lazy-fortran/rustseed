// Instead of curl and libgit2 for the first cargo, which builds from downloaded files: a transfer fails when it begins. This library
// also stands for the crate git2-curl, which connects the two
#![no_std]
#[macro_use]
mod absent;

pub unsafe fn register<Handle>(_: Handle) {}

static HANDLE: usize = 0;
answer!(*const usize, &HANDLE, curl_easy_init curl_multi_init curl_slist_append);
answer!(i32, 0, curl_global_init curl_easy_setopt curl_multi_setopt curl_multi_cleanup curl_multi_perform curl_multi_remove_handle
    curl_multi_timeout curl_multi_wait);
answer!((), (), curl_easy_cleanup curl_easy_reset curl_formfree curl_slist_free_all);
answer!(i32, 7, curl_easy_perform curl_easy_getinfo curl_multi_add_handle); // no connection
answer!(*const u8, b"this cargo works without a network\0".as_ptr(), curl_easy_strerror curl_multi_strerror
    curl_share_strerror);
answer!(usize, 0, curl_multi_info_read curl_version_info);
