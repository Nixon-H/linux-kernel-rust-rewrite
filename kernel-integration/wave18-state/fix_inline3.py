import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
# bcma
p=root/'drivers/bcma/driver_gmac_cmn_rust.rs'; t=p.read_text()
t=t.replace('''    fn __mutex_init(
        lock: *mut bindings::mutex,
        name: *const core::ffi::c_char,
        key: *mut bindings::lock_class_key,
    );''','''    fn mutex_init_generic(lock: *mut bindings::mutex);''')
t=t.replace('''        __mutex_init(
            core::ptr::addr_of_mut!((*gc).phy_mutex),
            b"&gc->phy_mutex\\0".as_ptr().cast(),
            core::ptr::addr_of_mut!(PHY_MUTEX_KEY).cast(),
        );''','''        mutex_init_generic(core::ptr::addr_of_mut!((*gc).phy_mutex));''')
p.write_text(t)
# base/module
p=root/'drivers/base/module_rust.rs'; t=p.read_text()
t=t.replace('''    fn __mutex_init(
        lock: *mut bindings::mutex,
        name: *const core::ffi::c_char,
        key: *mut bindings::lock_class_key,
    );''','''    fn mutex_init_generic(lock: *mut bindings::mutex);''')
t=re.sub(r'__mutex_init\(\s*core::ptr::addr_of_mut!\(\(\*mod_\)\.module_mutex\)[^;]*?\);',
         'mutex_init_generic(core::ptr::addr_of_mut!((*mod_).module_mutex));', t, flags=re.S)
p.write_text(t)
# acpi/reboot
p=root/'drivers/acpi/reboot_rust.rs'; t=p.read_text()
t=t.replace('    fn mdelay(msecs: c_ulong);\n','')
t=t.replace('unsafe { mdelay(15) };','unsafe { rust_mdelay(15) };')
if 'fn rust_mdelay' not in t:
    t=t.replace('unsafe extern "C" {','fn rust_mdelay(msecs: c_ulong) {\n    let mut n = msecs;\n    while n > 0 {\n        unsafe { bindings::udelay(1000) };\n        n -= 1;\n    }\n}\n\nunsafe extern "C" {',1)
p.write_text(t)
print('patched 3')
