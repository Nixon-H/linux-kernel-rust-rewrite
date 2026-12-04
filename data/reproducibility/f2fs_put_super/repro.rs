use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use std::ffi::CString;
use std::process;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use std::time::Duration;

unsafe extern "C" {
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn ioctl(fd: c_int, request: c_ulong, arg: c_int) -> c_int;
    fn mount(
        source: *const c_char,
        target: *const c_char,
        fs: *const c_char,
        flags: c_ulong,
        data: *const c_void,
    ) -> c_int;
    fn mkdir(path: *const c_char, mode: c_uint) -> c_int;
    fn chdir(path: *const c_char) -> c_int;
    fn openat(dirfd: c_int, path: *const c_char, flags: c_int, mode: c_uint) -> c_int;
    fn write(fd: c_int, buf: *const c_void, len: usize) -> isize;
    fn quotactl(cmd: c_int, special: *const c_char, id: c_int, addr: *const c_char) -> c_int;
    fn umount2(target: *const c_char, flags: c_int) -> c_int;
}

const O_RDWR: c_int = 2;
const O_WRONLY: c_int = 1;
const O_CREAT: c_int = 0o100;
const O_APPEND: c_int = 0o2000;
const AT_FDCWD: c_int = -100;
const LOOP_SET_FD: c_ulong = 0x4c00;
const LOOP_CLR_FD: c_ulong = 0x4c01;
const MS_I_VERSION: c_ulong = 0x800000;
const MNT_DETACH: c_int = 2;
const Q_QUOTAON_GRP: c_int = 0x80000201u32 as i32;
const QFMT_VFS_V0: c_int = 2;

fn write_file(fd: c_int) {
    let mut data = [0u8; 32];
    data[4..6].copy_from_slice(&0x18u16.to_le_bytes());
    data[6..8].copy_from_slice(&0xfa00u16.to_le_bytes());
    data[8..16].copy_from_slice(&1u64.to_le_bytes());
    data[24..26].copy_from_slice(&2u16.to_le_bytes());
    data[26] = 5;
    unsafe {
        write(fd, data.as_ptr().cast(), data.len());
    }
}

fn quota_on(loopdev: &'static CString, quotafile: &'static CString) {
    unsafe {
        quotactl(
            Q_QUOTAON_GRP,
            loopdev.as_ptr(),
            QFMT_VFS_V0,
            quotafile.as_ptr(),
        );
    }
}

fn main() {
    let index = std::env::args()
        .nth(1)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let iterations = std::env::args()
        .nth(2)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(240);

    let image = CString::new("/f2fs.img").unwrap();
    let loopname = format!("/dev/loop{}", index);
    let loopdev = CString::new(loopname.clone()).unwrap();
    let loopdev = Box::leak(Box::new(loopdev));
    let target_name = format!("/bus{}", index);
    let target = CString::new(target_name.clone()).unwrap();
    let fstype = CString::new("f2fs").unwrap();
    let options = CString::new(
        "nouser_xattr,flush_merge,fsync_mode=posix,disable_ext_identify,\
         background_gc=sync,fsync_mode=strict,nobarrier,noinline_data,\
         nobarrier,quota,background_gc=off,noacl,noextent_cache,nodiscard,\
         active_logs=4,",
    )
    .unwrap();
    let file1 = CString::new("./file1").unwrap();
    let file1_static: &'static CString = Box::leak(Box::new(file1.clone()));

    unsafe {
        let backing = open(image.as_ptr(), O_RDWR, 0);
        if backing < 0 {
            eprintln!("open image failed: {}", std::io::Error::last_os_error());
            process::exit(1);
        }
        let loopfd = open(loopdev.as_ptr(), O_RDWR, 0);
        if loopfd < 0 {
            eprintln!("open loop failed: {}", std::io::Error::last_os_error());
            process::exit(1);
        }
        ioctl(loopfd, LOOP_CLR_FD, 0);
        if ioctl(loopfd, LOOP_SET_FD, backing) < 0 {
            eprintln!("LOOP_SET_FD failed: {}", std::io::Error::last_os_error());
            process::exit(1);
        }
        close(backing);
        close(loopfd);
        mkdir(target.as_ptr(), 0o700);
    }

    println!(
        "rust f2fs race start index={} iterations={}",
        index, iterations
    );

    for iter in 0..iterations {
        let mounted = unsafe {
            mount(
                loopdev.as_ptr(),
                target.as_ptr(),
                fstype.as_ptr(),
                MS_I_VERSION,
                options.as_ptr().cast(),
            )
        };
        if mounted < 0 {
            eprintln!(
                "mount failed iter={}: {}",
                iter,
                std::io::Error::last_os_error()
            );
            break;
        }
        unsafe {
            chdir(target.as_ptr());
        }
        let fd = unsafe {
            openat(
                AT_FDCWD,
                file1.as_ptr(),
                O_CREAT | O_APPEND | O_WRONLY,
                0o524,
            )
        };
        if fd >= 0 {
            let stop = Arc::new(AtomicBool::new(false));
            let writer_stop = Arc::clone(&stop);
            let write_thread = thread::spawn(move || {
                while !writer_stop.load(Ordering::Relaxed) {
                    write_file(fd);
                }
            });
            thread::sleep(Duration::from_micros(((iter * 37) % 200) as u64));
            let qloop: &'static CString = loopdev;
            let qfile: &'static CString = file1_static;
            quota_on(qloop, qfile);
            stop.store(true, Ordering::Relaxed);
            let _ = write_thread.join();
            unsafe {
                close(fd);
            }
        }
        unsafe {
            chdir(c"/".as_ptr());
            umount2(target.as_ptr(), MNT_DETACH);
        }
        println!(
            "rust f2fs race iteration complete index={} iter={}",
            index, iter
        );
    }

    unsafe {
        let loopfd = open(loopdev.as_ptr(), O_RDWR, 0);
        if loopfd >= 0 {
            ioctl(loopfd, LOOP_CLR_FD, 0);
            close(loopfd);
        }
    }
    println!("rust f2fs race complete index={}", index);
}
