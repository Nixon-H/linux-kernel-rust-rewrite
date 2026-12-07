from pathlib import Path
root=Path('/home/ubuntu/linux-7.3.7')
h=root/'rust/bindings/bindings_helper.h'; t=h.read_text()
if '#include <crypto/utils.h>' not in t:
    t=t.replace('#include <crypto/nh.h>','#include <crypto/utils.h>\n#include <crypto/nh.h>')
    h.write_text(t)
m=root/'lib/Makefile'; t=m.read_text()
t=t.replace('obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm.o','obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm_rust.o')
t=t.replace('obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm.o','obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm_rust.o')
m.write_text(t)
r=root/'lib/textsearch_rust.rs'; t=r.read_text()
if 'fn ts_bm_init' not in t:
    t=t.replace('    fn ts_kmp_init() -> c_int;','    fn ts_kmp_init() -> c_int;\n    fn ts_bm_init() -> c_int;\n    fn ts_fsm_init() -> c_int;')
    t=t.replace('            let _ = ts_kmp_init();','            let _ = ts_kmp_init();\n            let _ = ts_bm_init();\n            let _ = ts_fsm_init();')
    r.write_text(t)
p=root/'lib/math/tests/Makefile'; t=p.read_text().replace('+= polynomial_kunit.o','+= polynomial_kunit_rust.o'); p.write_text(t)
for rej in root.rglob('*.rej'): rej.unlink()
print('resolved')
