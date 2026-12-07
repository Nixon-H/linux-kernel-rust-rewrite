import re
from pathlib import Path
p=Path('/home/ubuntu/kernel2/drivers/base/module_rust.rs'); t=p.read_text()
t=t.replace('''    fn __mutex_init(
        lock: *mut bindings::mutex,
        name: *const c_char,
        key: *mut bindings::lock_class_key,
    );''','''    fn mutex_init_generic(lock: *mut bindings::mutex);''')
t=re.sub(r'__mutex_init\(\s*mutex,\s*c"drivers_dir_mutex"\.as_ptr\(\),\s*DRIVERS_DIR_MUTEX\s*\.key\s*\.get\(\)\s*\.cast::<bindings::lock_class_key>\(\),\s*\);',
         'mutex_init_generic(mutex);', t, flags=re.S)
p.write_text(t); print('__mutex_init' in p.read_text())
