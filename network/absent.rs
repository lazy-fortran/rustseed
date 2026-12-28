// C libraries without which cargo works too. Nearly all of their functions answer that they failed. libgit2 would fetch packages from
// repositories of git, SQLite would note when a downloaded file was used last
#![allow(clippy::missing_safety_doc)]

macro_rules! answer {
    ($type:ty, $value:expr, $($name:ident)*) => {
        $(#[no_mangle]
        pub unsafe extern "C" fn $name() -> $type {
            $value
        })*
    };
}

#[repr(C)]
pub struct Reason {
    text: *const u8,
    class: i32,
}
static mut REASON: Reason = Reason { text: b"this cargo works without git\0".as_ptr(), class: 0 };

answer!(*const Reason, core::ptr::addr_of!(REASON), git_error_last);
answer!(i32, 1, git_libgit2_init);
answer!(i32, 0, git_error_set_str git_checkout_init_options git_clone_init_options git_remote_init_callbacks
    git_repository_init_init_options git_status_init_options git_transport_register git_libgit2_features git_libgit2_opts git_libgit2_version
    git_repository_is_shallow git_submodule_update_strategy);
answer!((), (), git_error_clear git_odb_free git_buf_dispose git_commit_free git_config_free git_index_free git_object_free git_reference_free
    git_remote_free git_repository_free git_status_list_free git_submodule_free git_tree_entry_free git_tree_free);
answer!(i32, -1, git_odb_exists_prefix git_repository_odb git_transport_smart git_branch_lookup git_clone git_commit_lookup git_commit_tree git_config_get_bool git_config_get_string_buf git_config_new
    git_config_open_default git_config_set_bool git_cred_default_new git_cred_ssh_key_from_agent git_cred_username_new
    git_cred_userpass_plaintext_new git_ignore_path_is_ignored git_index_get_bypath git_object_lookup git_object_peel git_object_short_id
    git_reference_name_to_id git_remote_create_anonymous git_remote_fetch git_repository_config git_repository_discover
    git_repository_head git_repository_index git_repository_init_ext git_repository_open git_reset git_revparse_single git_status_file
    git_status_list_new git_submodule_foreach git_submodule_init git_submodule_lookup git_submodule_open git_tree_entry_bypath
    git_tree_entry_to_object);
// Nobody asks for these after the failures above
answer!(usize, 0, git_blob_rawcontent git_blob_rawsize git_index_entrycount git_index_get_byindex git_object_id git_object_type git_tree_entry_id
    git_reference_target git_repository_path git_repository_workdir git_status_byindex git_status_list_entrycount
    git_submodule_head_id git_submodule_name git_submodule_path git_submodule_url git_tag_target_id);

// The names of versions in git: 20 bytes, written as 40 digits. A file Cargo.lock may contain them
#[no_mangle]
pub unsafe extern "C" fn git_oid_fromstrn(to: *mut u8, text: *const u8, length: usize) -> i32 {
    if length > 40 {
        return -1;
    }
    for i in 0..40 {
        let digit = match if i < length { *text.add(i) } else { b'0' } {
            c @ b'0'..=b'9' => c - b'0',
            c @ b'a'..=b'f' => c - b'a' + 10,
            c @ b'A'..=b'F' => c - b'A' + 10,
            _ => return -1,
        };
        let byte = to.add(i / 2);
        *byte = if i % 2 == 0 { digit << 4 } else { *byte | digit };
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn git_oid_tostr(to: *mut u8, size: usize, id: *const u8) -> *mut u8 {
    let length = if size > 40 { 40 } else { size.max(1) - 1 };
    for i in 0..length {
        let byte = *id.add(i / 2);
        *to.add(i) = b"0123456789abcdef"[(if i % 2 == 0 { byte >> 4 } else { byte & 15 }) as usize];
    }
    if size > 0 {
        *to.add(length) = 0;
    }
    to
}
#[no_mangle]
pub unsafe extern "C" fn git_oid_equal(a: *const u8, b: *const u8) -> i32 {
    (0..20).all(|i| *a.add(i) == *b.add(i)) as i32
}

// OpenSSL and libssh2 are only prepared
answer!(i32, 0, OPENSSL_init_ssl libssh2_init libssh2_exit);

// SQLite cannot open any file (14), which cargo expects in a folder that it may only read
answer!(i32, 14, sqlite3_open_v2 sqlite3_errcode sqlite3_extended_errcode sqlite3_prepare_v3 sqlite3_step);
answer!(i32, 3050000, sqlite3_libversion_number);
answer!(i32, 1, sqlite3_threadsafe sqlite3_get_autocommit);
answer!(*const u8, b"this cargo works without SQLite\0".as_ptr(), sqlite3_errmsg sqlite3_errstr sqlite3_column_name sqlite3_mutex_alloc);
answer!((), (), sqlite3_mutex_free);
answer!(i32, 0, sqlite3_bind_blob64 sqlite3_bind_int64 sqlite3_bind_null sqlite3_bind_parameter_count sqlite3_bind_text64
    sqlite3_bind_zeroblob sqlite3_bind_double sqlite3_busy_timeout sqlite3_clear_bindings sqlite3_close sqlite3_column_bytes
    sqlite3_column_count sqlite3_column_type sqlite3_error_offset sqlite3_extended_result_codes sqlite3_finalize sqlite3_keyword_check
    sqlite3_reset);
answer!(i64, 0, sqlite3_changes64 sqlite3_column_int64);
answer!(f64, 0.0, sqlite3_column_double);
answer!(*const u8, core::ptr::null(), sqlite3_column_blob sqlite3_column_text sqlite3_db_filename);

// liblzma: the program that builds rustc would unpack what it downloads, but nothing is downloaded. 11 means a wrong use
answer!(i32, 11, lzma_auto_decoder lzma_code lzma_easy_encoder lzma_stream_buffer_decode lzma_stream_decoder lzma_stream_encoder);
answer!((), (), lzma_end);
