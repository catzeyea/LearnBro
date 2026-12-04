//! sqlite-vec (Vektorsuche) statisch registrieren.
//!
//! Das Crate `sqlite-vec` (https://docs.rs/sqlite-vec) kompiliert die
//! C-Erweiterung mit ein. Registriert wird sie über
//! `sqlite3_auto_extension` (https://www.sqlite.org/c3ref/auto_extension.html),
//! danach hat jede neue Verbindung `vec0` und die `vec_*`-Funktionen.
//!
//! Das ist die einzige Stelle mit `unsafe` im Projekt. Begründung:
//! - Das Crate deklariert `sqlite3_vec_init` als `extern "C" fn()`, die echte
//!   C-Funktion hat aber die Standard-Signatur eines SQLite-Einstiegspunkts
//!   `(sqlite3*, char**, const sqlite3_api_routines*) -> int` (siehe
//!   `sqlite-vec.h` im Crate). Deshalb der `transmute` auf genau diese
//!   Signatur, wie im Crate-Umfeld üblich.
//! - `Once` sorgt dafür, dass nur einmal registriert wird.
//! - Muss vor dem Öffnen der ersten Verbindung laufen; [`super::Db`] ruft
//!   es in `open*` auf.

#![allow(unsafe_code)]

use std::os::raw::{c_char, c_int};
use std::sync::Once;

use rusqlite::ffi::{sqlite3, sqlite3_api_routines, sqlite3_auto_extension};

type EntryPoint =
    unsafe extern "C" fn(*mut sqlite3, *mut *mut c_char, *const sqlite3_api_routines) -> c_int;

static INIT: Once = Once::new();

/// Registriert sqlite-vec für alle künftigen Verbindungen (idempotent).
pub(crate) fn register() {
    INIT.call_once(|| {
        // SAFETY: siehe Moduldoku – gleiche ABI wie ein SQLite-Einstiegspunkt,
        // statische Funktion, einmalige Registrierung.
        unsafe {
            let f: EntryPoint = std::mem::transmute::<unsafe extern "C" fn(), EntryPoint>(
                sqlite_vec::sqlite3_vec_init,
            );
            sqlite3_auto_extension(Some(f));
        }
    });
}
