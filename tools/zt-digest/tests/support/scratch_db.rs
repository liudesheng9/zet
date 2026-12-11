//! A direct connection to a scratch archive for tests that must store what no zt tool may write
//! (damaged text, a damaged receipt). It registers the SQL functions zt's own connections give
//! the archive's triggers: the writer epoch (the fence that refuses older writers) and the Card
//! title. Keep the epoch equal to zt's `WRITER_EPOCH` (src/coord.rs).

use std::path::Path;

pub fn open_scratch_db(path: &Path) -> rusqlite::Connection {
    use rusqlite::ffi;
    use std::ffi::{CStr, c_int};

    unsafe extern "C" fn writer_epoch(
        ctx: *mut ffi::sqlite3_context, _: c_int, _: *mut *mut ffi::sqlite3_value,
    ) {
        // SAFETY: SQLite supplies a live result context for this callback.
        unsafe { ffi::sqlite3_result_int64(ctx, 5_i64) };
    }

    unsafe extern "C" fn card_title(
        ctx: *mut ffi::sqlite3_context, _: c_int, args: *mut *mut ffi::sqlite3_value,
    ) {
        // SAFETY: Registered with arity one, so SQLite supplies one live value and context.
        // SQLITE_TRANSIENT makes SQLite copy the result before the callback returns.
        unsafe {
            let value = *args;
            let ptr = ffi::sqlite3_value_text(value);
            let bytes = if ptr.is_null() {
                &[][..]
            } else {
                std::slice::from_raw_parts(ptr, ffi::sqlite3_value_bytes(value) as usize)
            };
            let title = std::str::from_utf8(bytes).unwrap_or_default()
                .lines()
                .find(|line| !line.trim().is_empty())
                .and_then(|line| line.trim_start().strip_prefix("# "))
                .unwrap_or_default()
                .trim();
            ffi::sqlite3_result_text(ctx, title.as_ptr().cast(), title.len() as c_int, ffi::SQLITE_TRANSIENT());
        }
    }

    let conn = rusqlite::Connection::open(path).expect("open the scratch archive");
    conn.busy_timeout(std::time::Duration::from_secs(10)).expect("set the scratch archive timeout");
    // This crate uses bundled SQLite without rusqlite's functions feature.
    let register = |name: &CStr, arity, callback| {
        // SAFETY: The connection owns the live handle, and the callbacks hold no external state.
        let result = unsafe {
            ffi::sqlite3_create_function_v2(
                conn.handle(), name.as_ptr(), arity, ffi::SQLITE_UTF8 | ffi::SQLITE_DETERMINISTIC,
                std::ptr::null_mut(), Some(callback), None, None, None,
            )
        };
        assert_eq!(result, ffi::SQLITE_OK, "register {name:?} for the scratch archive");
    };
    register(c"zt_writer_epoch", 0, writer_epoch);
    register(c"zt_card_title", 1, card_title);
    conn
}
