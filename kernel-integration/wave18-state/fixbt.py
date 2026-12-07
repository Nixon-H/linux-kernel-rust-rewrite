from pathlib import Path
p=Path('/home/ubuntu/linux-7.3.7/lib/Makefile'); t=p.read_text()
t=t.replace('obj-$(CONFIG_BTREE) += btree_rust.o','obj-y += btree_rust.o')
p.write_text(t); print('ok')
