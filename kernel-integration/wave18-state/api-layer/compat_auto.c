// SPDX-License-Identifier: GPL-2.0
// Auto-generated rust_helper wrappers for static-inline kernel APIs.
#include <linux/types.h>
#include <linux/sched_clock.h>
#include <net/netns/generic.h>
#include <linux/dmi.h>
#include <linux/proc_fs.h>
#include <linux/irqchip.h>
#include <linux/sysctl.h>
#include <asm/io.h>
#include <linux/srcu.h>
#include <linux/gpio/driver.h>
#include <linux/of_mdio.h>
#include <linux/io-64-nonatomic-lo-hi.h>
#include <linux/efi.h>
#include <linux/msi.h>
#include <linux/nvmem-provider.h>
#include <linux/pinctrl/consumer.h>
#include <drm/drm_managed.h>
#include <soc/tegra/fuse.h>
#include <net/sch_generic.h>
#include <linux/crc32.h>
#include <linux/gpio/legacy.h>
#include <asm-generic/irq_regs.h>
#include <linux/sh_intc.h>
#include <linux/dma-direct.h>
#include <asm-generic/cacheflush.h>
#include <linux/phy.h>
#include <linux/soc/ti/omap1-io.h>
#include <linux/syscalls.h>
#include <linux/sched.h>
#include <linux/mmap_lock.h>
#include <linux/kasan.h>
#include <linux/utsname.h>
#include <asm/xen/page.h>
#include <asm/mce.h>
#include <asm/msr.h>
#include <linux/highmem-internal.h>
#include <linux/swiotlb.h>
#include <linux/smp.h>
#include <linux/key.h>
#include <linux/pm_domain.h>
#include <linux/irqchip/chained_irq.h>
#include <linux/etherdevice.h>
#include <linux/of_net.h>
#include <linux/of_irq.h>
#include <asm-generic/sections.h>
#include <linux/msi_api.h>
#include <linux/of_graph.h>
#include <linux/nvmem-consumer.h>
#include <linux/suspend.h>
#include <linux/security.h>
#include <linux/clocksource.h>
#include <linux/workqueue.h>
#include <linux/cacheinfo.h>
#include <asm/apic.h>
#include <linux/bpf.h>
#include <linux/pm_opp.h>
#include <linux/property.h>
#include <linux/pm_wakeup.h>
#include <linux/gpio/consumer.h>
#include <linux/leds.h>
#include <linux/clk-provider.h>
#include <linux/of_platform.h>
#include <linux/pwm.h>
#include <linux/reset-controller.h>
#include <linux/thermal.h>
#include <linux/dma-fence.h>
#include <linux/dma-mapping.h>
#include <net/ip6_fib.h>
#include <linux/fs.h>
#include <linux/irqdomain.h>
#include <linux/irqdesc.h>
#include <linux/jump_label.h>
#include <linux/kref.h>
#include <linux/ktime.h>
#include <linux/rculist.h>
#include <linux/bottom_half.h>
#include <linux/uidgid.h>
#include <linux/of_address.h>
#include <linux/of_clk.h>
#include <linux/spi/spi.h>
#include <linux/pci.h>
#include <linux/percpu-refcount.h>
#include <asm-generic/io.h>
#include <linux/regulator/consumer.h>
#include <linux/reset.h>
#include <linux/serdev.h>
#include <linux/mfd/syscon.h>
#include <linux/sysfs.h>
#include <linux/mm.h>
#include <xen/xen.h>
#include <net/xfrm.h>
#include <linux/device.h>
#include <linux/regmap.h>
#include <linux/of.h>
#include <linux/delay.h>
#include <linux/debugfs.h>
#include <linux/i2c.h>
#include <linux/kstrtox.h>
#include <linux/skbuff.h>
#include <linux/netdevice.h>
#include <linux/io.h>
#include <linux/irq.h>
#include <linux/platform_device.h>
#include <linux/spinlock.h>
#include <linux/mutex.h>
#include <linux/slab.h>
#include <linux/gfp.h>
#include <linux/printk.h>
#include <linux/interrupt.h>
#include <linux/clk.h>
#include <linux/phy/phy.h>
#include <linux/pm_runtime.h>
#include <linux/regulator/driver.h>
// SPDX-License-Identifier: GPL-2.0
// Auto-generated rust_helper wrappers for static-inline kernel APIs.

__rust_helper void * rust_helper_devm_kzalloc(struct device *dev, size_t size, gfp_t gfp)
{
return devm_kzalloc(dev, size, gfp);
}

__rust_helper int rust_helper_regmap_update_bits(struct regmap *map, unsigned int reg,
				     unsigned int mask, unsigned int val)
{
return regmap_update_bits(map, reg, mask, val);
}

__rust_helper void rust_helper_usleep_range(unsigned long min, unsigned long max)
{
usleep_range(min, max);
}

__rust_helper struct device_node * rust_helper_of_find_compatible_node(struct device_node *from,
						const char *type,
						const char *compat)
{
return of_find_compatible_node(from, type, compat);
}


__rust_helper struct property * rust_helper_of_find_property(const struct device_node *np,
						const char *name,
						int *lenp)
{
return of_find_property(np, name, lenp);
}

__rust_helper int rust_helper_i2c_master_send(const struct i2c_client *client,
				  const char *buf, int count)
{
return i2c_master_send(client, buf, count);
}

__rust_helper int rust_helper_of_property_read_u32(const struct device_node *np,
				       const char *propname,
				       u32 *out_value)
{
return of_property_read_u32(np, propname, out_value);
}


__rust_helper void * rust_helper_netdev_priv(const struct net_device *dev)
{
return netdev_priv(dev);
}

__rust_helper int rust_helper_of_property_read_u32_array(const struct device_node *np,
					     const char *propname,
					     u32 *out_values, size_t sz)
{
return of_property_read_u32_array(np, propname, out_values, sz);
}

__rust_helper int __must_check rust_helper_kstrtoul(const char *s, unsigned int base, unsigned long *res)
{
return kstrtoul(s, base, res);
}

__rust_helper void rust_helper_kfree_skb(struct sk_buff *skb)
{
kfree_skb(skb);
}

__rust_helper unsigned long rust_helper_virt_to_phys(volatile void *address)
{
return virt_to_phys(address);
}

__rust_helper struct pt_regs * rust_helper_set_irq_regs(struct pt_regs *new_regs)
{
return set_irq_regs(new_regs);
}

__rust_helper void rust_helper_list_del(struct list_head *entry)
{
list_del(entry);
}

__rust_helper void rust_helper_of_node_put(struct device_node *node)
{
of_node_put(node);
}


__rust_helper void rust_helper_irq_set_chip_and_handler(unsigned int irq,
					    const struct irq_chip *chip,
					    irq_flow_handler_t handle)
{
irq_set_chip_and_handler(irq, chip, handle);
}

__rust_helper unsigned long rust_helper_arch_local_irq_save(void)
{
return arch_local_irq_save();
}

__rust_helper bool rust_helper_queue_work(struct workqueue_struct *wq,
			      struct work_struct *work)
{
return queue_work(wq, work);
}

__rust_helper const void * rust_helper_of_device_get_match_data(const struct device *dev)
{
return of_device_get_match_data(dev);
}

__rust_helper void rust_helper_outb_p(u8 value, unsigned long addr)
{
outb_p(value, addr);
}

__rust_helper void * rust_helper_dev_get_platdata(const struct device *dev)
{
return dev_get_platdata(dev);
}

__rust_helper void rust_helper_platform_set_drvdata(struct platform_device *pdev,
					void *data)
{
platform_set_drvdata(pdev, data);
}

__rust_helper int rust_helper_i2c_check_functionality(struct i2c_adapter *adap, u32 func)
{
return i2c_check_functionality(adap, func);
}

__rust_helper int rust_helper_regmap_write_bits(struct regmap *map, unsigned int reg,
				    unsigned int mask, unsigned int val)
{
return regmap_write_bits(map, reg, mask, val);
}

__rust_helper int __must_check rust_helper_sysfs_create_file(struct kobject *kobj,
						 const struct attribute *attr)
{
return sysfs_create_file(kobj, attr);
}

__rust_helper int rust_helper_pm_runtime_get_sync(struct device *dev)
{
return pm_runtime_get_sync(dev);
}

__rust_helper struct irq_domain * rust_helper_irq_domain_create_linear(struct fwnode_handle *fwnode,
							  unsigned int size,
							  const struct irq_domain_ops *ops,
							  void *host_data)
{
return irq_domain_create_linear(fwnode, size, ops, host_data);
}



__rust_helper void rust_helper_debugfs_remove_recursive(struct dentry *dentry)
{
debugfs_remove_recursive(dentry);
}

__rust_helper unsigned int rust_helper_irq_find_mapping(struct irq_domain *domain,
					    irq_hw_number_t hwirq)
{
return irq_find_mapping(domain, hwirq);
}

__rust_helper void * rust_helper_dma_alloc_coherent(struct device *dev, size_t size,
		dma_addr_t *dma_handle, gfp_t gfp)
{
return dma_alloc_coherent(dev, size, dma_handle, gfp);
}

__rust_helper void * rust_helper_devm_kcalloc(struct device *dev, size_t n, size_t size, gfp_t flags)
{
return devm_kcalloc(dev, n, size, flags);
}

__rust_helper void rust_helper_dma_free_coherent(struct device *dev, size_t size,
		void *cpu_addr, dma_addr_t dma_handle)
{
dma_free_coherent(dev, size, cpu_addr, dma_handle);
}

__rust_helper int rust_helper_pci_register_driver(struct pci_driver *drv)
{
return pci_register_driver(drv);
}


__rust_helper struct clk * rust_helper_devm_clk_get(struct device *dev, const char *id)
{
return devm_clk_get(dev, id);
}

__rust_helper void * rust_helper_page_address(const struct page *page)
{
return page_address(page);
}

__rust_helper struct device_node * rust_helper_of_find_matching_node(struct device_node *from,
	const struct of_device_id *matches)
{
return of_find_matching_node(from, matches);
}


__rust_helper bool rust_helper_of_machine_is_compatible(const char *compat)
{
return of_machine_is_compatible(compat);
}

__rust_helper int rust_helper_regmap_clear_bits(struct regmap *map,
				    unsigned int reg, unsigned int bits)
{
return regmap_clear_bits(map, reg, bits);
}

__rust_helper struct platform_device * rust_helper_platform_device_register_simple(const char *name, int id,
		const struct resource *res, unsigned int num)
{
return platform_device_register_simple(name, id, res, num);
}

__rust_helper void rust_helper_pm_runtime_put(struct device *dev)
{
pm_runtime_put(dev);
}

__rust_helper const char * rust_helper_of_node_get_device_type(const struct device_node *np)
{
return of_node_get_device_type(np);
}

__rust_helper void rust_helper_irq_set_handler_locked(struct irq_data *data,
					  irq_flow_handler_t handler)
{
irq_set_handler_locked(data, handler);
}

__rust_helper struct irq_domain * rust_helper_irq_find_host(struct device_node *node)
{
return irq_find_host(node);
}



__rust_helper int rust_helper_of_property_read_string(const struct device_node *np,
					  const char *propname,
					  const char **out_string)
{
return of_property_read_string(np, propname, out_string);
}

__rust_helper u32 rust_helper_i2c_get_functionality(struct i2c_adapter *adap)
{
return i2c_get_functionality(adap);
}

__rust_helper int __must_check rust_helper_kstrtol(const char *s, unsigned int base, long *res)
{
return kstrtol(s, base, res);
}

__rust_helper int rust_helper_of_property_count_strings(const struct device_node *np,
					    const char *propname)
{
return of_property_count_strings(np, propname);
}


__rust_helper struct device_node * rust_helper_of_parse_phandle(const struct device_node *np,
						   const char *phandle_name,
						   int index)
{
return of_parse_phandle(np, phandle_name, index);
}


__rust_helper struct device_node * rust_helper_of_find_node_by_name(struct device_node *from,
	const char *name)
{
return of_find_node_by_name(from, name);
}


__rust_helper int rust_helper_pci_domain_nr(struct pci_bus *bus)
{
return pci_domain_nr(bus);
}

__rust_helper void rust_helper_print_hex_dump_debug(const char *prefix_str, int prefix_type,
					int rowsize, int groupsize,
					const void *buf, size_t len, bool ascii)
{
print_hex_dump_debug(prefix_str, prefix_type, rowsize, groupsize, buf, len, ascii);
}

__rust_helper struct device_node * rust_helper_of_find_matching_node_and_match(struct device_node *from,
	const struct of_device_id *matches,
	const struct of_device_id **match)
{
return of_find_matching_node_and_match(from, matches, match);
}

__rust_helper bool rust_helper_queue_delayed_work(struct workqueue_struct *wq,
				      struct delayed_work *dwork,
				      unsigned long delay)
{
return queue_delayed_work(wq, dwork, delay);
}


__rust_helper bool rust_helper_of_property_present(const struct device_node *np, const char *propname)
{
return of_property_present(np, propname);
}

__rust_helper unsigned long rust_helper_jump_entry_code(const struct jump_entry *entry)
{
return jump_entry_code(entry);
}


__rust_helper bool rust_helper_of_have_populated_dt(void)
{
return of_have_populated_dt();
}

__rust_helper const void * rust_helper_of_get_property(const struct device_node *node,
				const char *name,
				int *lenp)
{
return of_get_property(node, name, lenp);
}

__rust_helper struct device_node * rust_helper_of_find_node_by_type(struct device_node *from,
	const char *type)
{
return of_find_node_by_type(from, type);
}

__rust_helper struct device_node * rust_helper_of_find_node_by_path(const char *path)
{
return of_find_node_by_path(path);
}

__rust_helper s64 rust_helper_percpu_counter_sum_positive(struct percpu_counter *fbc)
{
return percpu_counter_sum_positive(fbc);
}

__rust_helper void rust_helper_pm_runtime_use_autosuspend(struct device *dev)
{
pm_runtime_use_autosuspend(dev);
}

__rust_helper kuid_t rust_helper_make_kuid(struct user_namespace *from, uid_t uid)
{
return make_kuid(from, uid);
}

__rust_helper void rust_helper_remove_inode_hash(struct inode *inode)
{
remove_inode_hash(inode);
}

__rust_helper struct filename * rust_helper_getname(const char __user *name)
{
return getname(name);
}

__rust_helper bool rust_helper_dir_emit_dots(struct file *file, struct dir_context *ctx)
{
return dir_emit_dots(file, ctx);
}

__rust_helper void rust_helper_percpu_ref_put(struct percpu_ref *ref)
{
percpu_ref_put(ref);
}

__rust_helper int rust_helper_pfn_valid(unsigned long pfn)
{
return pfn_valid(pfn);
}


__rust_helper union acpi_object * rust_helper_acpi_evaluate_dsm_typed(acpi_handle handle,
							 const guid_t *guid,
							 u64 rev, u64 func,
							 union acpi_object *argv4,
							 acpi_object_type type)
{
return acpi_evaluate_dsm_typed(handle, guid, rev, func, argv4, type);
}

__rust_helper int rust_helper_clk_set_parent(struct clk *clk, struct clk *parent)
{
return clk_set_parent(clk, parent);
}

__rust_helper int rust_helper_of_property_read_u32_index(const struct device_node *np,
			const char *propname, u32 index, u32 *out_value)
{
return of_property_read_u32_index(np, propname, index, out_value);
}

__rust_helper u64 rust_helper_ktime_get_ns(void)
{
return ktime_get_ns();
}

__rust_helper void rust_helper_ndelay(unsigned long x)
{
ndelay(x);
}


__rust_helper int rust_helper_regulator_bulk_enable(int num_consumers,
					struct regulator_bulk_data *consumers)
{
return regulator_bulk_enable(num_consumers, consumers);
}

__rust_helper void rust_helper_irq_set_probe(unsigned int irq)
{
irq_set_probe(irq);
}

__rust_helper void * rust_helper_irq_get_handler_data(unsigned int irq)
{
return irq_get_handler_data(irq);
}



__rust_helper void rust_helper_irq_set_status_flags(unsigned int irq, unsigned long set)
{
irq_set_status_flags(irq, set);
}

__rust_helper struct device_node * rust_helper_of_get_child_by_name(const struct device_node *node,
					const char *name)
{
return of_get_child_by_name(node, name);
}



__rust_helper ktime_t rust_helper_ktime_add_us(const ktime_t kt, const u64 usec)
{
return ktime_add_us(kt, usec);
}

__rust_helper int rust_helper_ida_alloc(struct ida *ida, gfp_t gfp)
{
return ida_alloc(ida, gfp);
}

__rust_helper int rust_helper_regmap_assign_bits(struct regmap *map, unsigned int reg,
				     unsigned int bits, bool value)
{
return regmap_assign_bits(map, reg, bits, value);
}

__rust_helper int rust_helper_of_property_read_string_index(const struct device_node *np,
						const char *propname,
						int index, const char **output)
{
return of_property_read_string_index(np, propname, index, output);
}

__rust_helper void rust_helper_resource_list_add_tail(struct resource_entry *entry,
					  struct list_head *head)
{
resource_list_add_tail(entry, head);
}

__rust_helper int rust_helper_fwnode_property_count_u32(const struct fwnode_handle *fwnode,
					    const char *propname)
{
return fwnode_property_count_u32(fwnode, propname);
}

__rust_helper struct device_node * rust_helper_of_get_next_available_child(const struct device_node *node, struct device_node *prev)
{
return of_get_next_available_child(node, prev);
}

__rust_helper int rust_helper_regulator_list_voltage(struct regulator *regulator, unsigned selector)
{
return regulator_list_voltage(regulator, selector);
}

__rust_helper int rust_helper_rdmsrq_safe(u32 msr, u64 *p)
{
return rdmsrq_safe(msr, p);
}

__rust_helper u64 rust_helper_ktime_get_coarse_boottime_ns(void)
{
return ktime_get_coarse_boottime_ns();
}


__rust_helper void rust_helper_dev_kfree_skb_any(struct sk_buff *skb)
{
dev_kfree_skb_any(skb);
}

__rust_helper void rust_helper_local_bh_disable(void)
{
local_bh_disable();
}

__rust_helper const char * rust_helper_pci_name(const struct pci_dev *pdev)
{
return pci_name(pdev);
}

__rust_helper bool rust_helper_napi_schedule(struct napi_struct *n)
{
return napi_schedule(n);
}

__rust_helper struct xfrm_state * rust_helper_xfrm_input_state(struct sk_buff *skb)
{
return xfrm_input_state(skb);
}


__rust_helper int rust_helper_skb_cow(struct sk_buff *skb, unsigned int headroom)
{
return skb_cow(skb, headroom);
}

__rust_helper void rust_helper_skb_queue_purge(struct sk_buff_head *list)
{
skb_queue_purge(list);
}



__rust_helper struct device_node * rust_helper_of_get_parent(const struct device_node *node)
{
return of_get_parent(node);
}

__rust_helper int rust_helper_dma_coerce_mask_and_coherent(struct device *dev, u64 mask)
{
return dma_coerce_mask_and_coherent(dev, mask);
}

__rust_helper void rust_helper_idr_init(struct idr *idr)
{
idr_init(idr);
}

__rust_helper struct acpi_device * rust_helper_to_acpi_device_node(const struct fwnode_handle *fwnode)
{
return to_acpi_device_node(fwnode);
}


__rust_helper int rust_helper_i2c_master_recv(const struct i2c_client *client,
				  char *buf, int count)
{
return i2c_master_recv(client, buf, count);
}

__rust_helper struct device * rust_helper_bus_find_device_by_name(const struct bus_type *bus,
						     struct device *start,
						     const char *name)
{
return bus_find_device_by_name(bus, start, name);
}

__rust_helper struct platform_device * rust_helper_platform_device_register_data(struct device *parent, const char *name, int id,
		const void *data, size_t size)
{
return platform_device_register_data(parent, name, id, data, size);
}


__rust_helper int rust_helper_of_device_is_compatible(const struct device_node *device,
					  const char *name)
{
return of_device_is_compatible(device, name);
}

__rust_helper int rust_helper_pm_runtime_put_autosuspend(struct device *dev)
{
return pm_runtime_put_autosuspend(dev);
}

__rust_helper struct device_node * rust_helper_of_get_next_child(const struct device_node *node, struct device_node *prev)
{
return of_get_next_child(node, prev);
}

__rust_helper long rust_helper_clk_round_rate(struct clk *clk, unsigned long rate)
{
return clk_round_rate(clk, rate);
}


__rust_helper int rust_helper_clk_notifier_register(struct clk *clk,
					struct notifier_block *nb)
{
return clk_notifier_register(clk, nb);
}

__rust_helper int rust_helper_of_property_match_string(const struct device_node *np,
					   const char *propname,
					   const char *string)
{
return of_property_match_string(np, propname, string);
}



__rust_helper struct dev_pm_opp * rust_helper_dev_pm_opp_find_freq_ceil(struct device *dev,
					unsigned long *freq)
{
return dev_pm_opp_find_freq_ceil(dev, freq);
}

__rust_helper int rust_helper_dev_pm_opp_add(struct device *dev, unsigned long freq,
				 unsigned long u_volt)
{
return dev_pm_opp_add(dev, freq, u_volt);
}

__rust_helper void * rust_helper_i2c_get_clientdata(const struct i2c_client *client)
{
return i2c_get_clientdata(client);
}




__rust_helper void rust_helper_inode_lock(struct inode *inode)
{
inode_lock(inode);
}


__rust_helper bool __must_check rust_helper_dma_resv_trylock(struct dma_resv *obj)
{
return dma_resv_trylock(obj);
}

__rust_helper bool rust_helper_of_property_read_bool(const struct device_node *np,
					const char *propname)
{
return of_property_read_bool(np, propname);
}

__rust_helper void * rust_helper_pci_get_drvdata(struct pci_dev *pdev)
{
return pci_get_drvdata(pdev);
}



__rust_helper int rust_helper_xen_alloc_unpopulated_pages(unsigned int nr_pages,
		struct page **pages)
{
return xen_alloc_unpopulated_pages(nr_pages, pages);
}



__rust_helper u64 rust_helper_div_u64(u64 dividend, u32 divisor)
{
return div_u64(dividend, divisor);
}

__rust_helper void rust_helper_reinit_completion(struct completion *x)
{
reinit_completion(x);
}


__rust_helper s64 rust_helper_ktime_ms_delta(const ktime_t later, const ktime_t earlier)
{
return ktime_ms_delta(later, earlier);
}


__rust_helper u8 rust_helper_inb_p(unsigned long addr)
{
return inb_p(addr);
}


__rust_helper int rust_helper_of_device_compatible_match(const struct device_node *device,
					      const char *const *compat)
{
return of_device_compatible_match(device, compat);
}



__rust_helper void rust_helper_get_page(struct page *page)
{
get_page(page);
}

__rust_helper unsigned int rust_helper_refcount_read(const refcount_t *r)
{
return refcount_read(r);
}

__rust_helper struct net * rust_helper_dev_net(const struct net_device *dev)
{
return dev_net(dev);
}

__rust_helper struct sk_buff * rust_helper_alloc_skb(unsigned int size,
					gfp_t priority)
{
return alloc_skb(size, priority);
}

__rust_helper const struct btf_type * rust_helper_btf_type_by_id(const struct btf *btf,
						    u32 type_id)
{
return btf_type_by_id(btf, type_id);
}

__rust_helper struct dst_entry * rust_helper_skb_dst(const struct sk_buff *skb)
{
return skb_dst(skb);
}

__rust_helper __must_check int rust_helper_sk_add_backlog(struct sock *sk, struct sk_buff *skb,
					      unsigned int limit)
{
return sk_add_backlog(sk, skb, limit);
}

__rust_helper void rust_helper_put_net(struct net *net)
{
put_net(net);
}

__rust_helper unsigned int rust_helper_fib6_rules_seq_read(const struct net *net)
{
return fib6_rules_seq_read(net);
}

__rust_helper void rust_helper_nf_reset_ct(struct sk_buff *skb)
{
nf_reset_ct(skb);
}

__rust_helper void rust_helper_kref_init(struct kref *kref)
{
kref_init(kref);
}

__rust_helper void * rust_helper_kasan_reset_tag(const void *addr)
{
return kasan_reset_tag(addr);
}

__rust_helper void rust_helper_memzero_explicit(void *s, size_t count)
{
memzero_explicit(s, count);
}

__rust_helper void * rust_helper_folio_address(const struct folio *folio)
{
return folio_address(folio);
}

__rust_helper void rust_helper_seq_setwidth(struct seq_file *m, size_t size)
{
seq_setwidth(m, size);
}

__rust_helper struct folio * rust_helper_read_mapping_folio(struct address_space *mapping,
				pgoff_t index, struct file *file)
{
return read_mapping_folio(mapping, index, file);
}

__rust_helper void rust_helper_kref_get(struct kref *kref)
{
kref_get(kref);
}


__rust_helper void rust_helper_super_set_sysfs_name_id(struct super_block *sb)
{
super_set_sysfs_name_id(sb);
}

__rust_helper void rust_helper_mark_inode_dirty(struct inode *inode)
{
mark_inode_dirty(inode);
}

__rust_helper int rust_helper_fatal_signal_pending(struct task_struct *p)
{
return fatal_signal_pending(p);
}

__rust_helper void rust_helper_folio_put(struct folio *folio)
{
folio_put(folio);
}


__rust_helper int rust_helper_ida_alloc_min(struct ida *ida, unsigned int min, gfp_t gfp)
{
return ida_alloc_min(ida, min, gfp);
}

__rust_helper int rust_helper_fwnode_property_read_u32(const struct fwnode_handle *fwnode,
					   const char *propname, u32 *val)
{
return fwnode_property_read_u32(fwnode, propname, val);
}

__rust_helper void rust_helper_list_add_rcu(struct list_head *new, struct list_head *head)
{
list_add_rcu(new, head);
}


__rust_helper void rust_helper_generic_handle_irq_desc(struct irq_desc *desc)
{
generic_handle_irq_desc(desc);
}

__rust_helper void rust_helper___init_work(struct work_struct *work, int onstack)
{
    __init_work(work, onstack);
}

__rust_helper int rust_helper_acpi_get_cache_info(unsigned int cpu,
			unsigned int *levels, unsigned int *split_levels)
{
    return acpi_get_cache_info(cpu, levels, split_levels);
}

__rust_helper void rust_helper_apic_eoi(void)
{
    apic_eoi();
}



__rust_helper struct dev_pm_opp * rust_helper_dev_pm_opp_find_freq_floor(struct device *dev,
					unsigned long *freq)
{
    return dev_pm_opp_find_freq_floor(dev, freq);
}

__rust_helper void rust_helper_dev_pm_opp_remove(struct device *dev, unsigned long freq)
{
    dev_pm_opp_remove(dev, freq);
}

__rust_helper int rust_helper_dev_pm_opp_set_config(struct device *dev, struct dev_pm_opp_config *config)
{
    return dev_pm_opp_set_config(dev, config);
}

__rust_helper int rust_helper_dev_queue_xmit(struct sk_buff *skb)
{
    return dev_queue_xmit(skb);
}

__rust_helper unsigned int rust_helper_device_get_child_node_count(const struct device *dev)
{
    return device_get_child_node_count(dev);
}

__rust_helper int rust_helper_device_init_wakeup(struct device *dev, bool enable)
{
    return device_init_wakeup(dev, enable);
}

__rust_helper int rust_helper_device_property_read_u32(const struct device *dev,
					   const char *propname, u32 *val)
{
    return device_property_read_u32(dev, propname, val);
}

__rust_helper struct clk * rust_helper_devm_clk_get_enabled(struct device *dev,
					       const char *id)
{
    return devm_clk_get_enabled(dev, id);
}

__rust_helper struct gpio_desc * rust_helper_devm_fwnode_gpiod_get(struct device *dev,
					struct fwnode_handle *fwnode,
					const char *con_id,
					enum gpiod_flags flags,
					const char *label)
{
    return devm_fwnode_gpiod_get(dev, fwnode, con_id, flags, label);
}

__rust_helper int rust_helper_devm_led_classdev_register(struct device *parent,
					     struct led_classdev *led_cdev)
{
    return devm_led_classdev_register(parent, led_cdev);
}


__rust_helper int rust_helper_devm_of_platform_populate(struct device *dev)
{
    return devm_of_platform_populate(dev);
}

__rust_helper int rust_helper_devm_pm_opp_of_add_table(struct device *dev)
{
    return devm_pm_opp_of_add_table(dev);
}

__rust_helper struct pwm_chip * rust_helper_devm_pwmchip_alloc(struct device *parent,
						  unsigned int npwm,
						  size_t sizeof_priv)
{
    return devm_pwmchip_alloc(parent, npwm, sizeof_priv);
}

__rust_helper int rust_helper_devm_reset_controller_register(struct device *dev,
						 struct reset_controller_dev *rcdev)
{
    return devm_reset_controller_register(dev, rcdev);
}

__rust_helper struct thermal_zone_device * rust_helper_devm_thermal_of_zone_register(struct device *dev, int id, void *data,
							  const struct thermal_zone_device_ops *ops)
{
    return devm_thermal_of_zone_register(dev, id, data, ops);
}

__rust_helper signed long rust_helper_dma_fence_wait(struct dma_fence *fence, bool intr)
{
    return dma_fence_wait(fence, intr);
}

__rust_helper void * rust_helper_dmam_alloc_coherent(struct device *dev, size_t size,
		dma_addr_t *dma_handle, gfp_t gfp)
{
    return dmam_alloc_coherent(dev, size, dma_handle, gfp);
}

__rust_helper int rust_helper_fib6_rules_dump(struct net *net, struct notifier_block *nb,
				  struct netlink_ext_ack *extack)
{
    return fib6_rules_dump(net, nb, extack);
}

__rust_helper int rust_helper_gpiod_set_value(struct gpio_desc *desc, int value)
{
    return gpiod_set_value(desc, value);
}

__rust_helper void rust_helper_i2c_set_clientdata(struct i2c_client *client, void *data)
{
    i2c_set_clientdata(client, data);
}

__rust_helper void rust_helper_inode_unlock(struct inode *inode)
{
    inode_unlock(inode);
}

__rust_helper unsigned int rust_helper_irq_create_mapping(struct irq_domain *domain, irq_hw_number_t hwirq)
{
    return irq_create_mapping(domain, hwirq);
}

__rust_helper void * rust_helper_irq_desc_get_handler_data(struct irq_desc *desc)
{
    return irq_desc_get_handler_data(desc);
}

__rust_helper struct irq_domain * rust_helper_irq_domain_create_tree(struct fwnode_handle *fwnode,
							const struct irq_domain_ops *ops,
							void *host_data)
{
    return irq_domain_create_tree(fwnode, ops, host_data);
}

__rust_helper u32 rust_helper_irq_reg_readl(struct irq_chip_generic *gc,
				int reg_offset)
{
    return irq_reg_readl(gc, reg_offset);
}

__rust_helper void rust_helper_irq_set_nested_thread(unsigned int irq, bool nest)
{
    irq_set_nested_thread(irq, nest);
}

__rust_helper void rust_helper_irq_set_noprobe(unsigned int irq)
{
    irq_set_noprobe(irq);
}

__rust_helper unsigned long rust_helper_jump_entry_target(const struct jump_entry *entry)
{
    return jump_entry_target(entry);
}


__rust_helper int rust_helper_ktime_compare(const ktime_t cmp1, const ktime_t cmp2)
{
    return ktime_compare(cmp1, cmp2);
}

__rust_helper s64 rust_helper_ktime_us_delta(const ktime_t later, const ktime_t earlier)
{
    return ktime_us_delta(later, earlier);
}

__rust_helper int rust_helper_led_classdev_register(struct device *parent,
					struct led_classdev *led_cdev)
{
    return led_classdev_register(parent, led_cdev);
}

__rust_helper void rust_helper_list_del_rcu(struct list_head *entry)
{
    list_del_rcu(entry);
}

__rust_helper void rust_helper_local_bh_enable(void)
{
    local_bh_enable();
}

__rust_helper kgid_t rust_helper_make_kgid(struct user_namespace *from, gid_t gid)
{
    return make_kgid(from, gid);
}

__rust_helper int rust_helper_of_address_to_resource(struct device_node *dev, int index,
					 struct resource *r)
{
    return of_address_to_resource(dev, index, r);
}

__rust_helper struct clk * rust_helper_of_clk_get(struct device_node *np, int index)
{
    return of_clk_get(np, index);
}

__rust_helper struct clk * rust_helper_of_clk_get_by_name(struct device_node *np,
					     const char *name)
{
    return of_clk_get_by_name(np, name);
}

__rust_helper const char * rust_helper_of_clk_get_parent_name(const struct device_node *np,
						 int index)
{
    return of_clk_get_parent_name(np, index);
}

__rust_helper void rust_helper_of_clk_init(const struct of_device_id *matches)
{
    of_clk_init(matches);
}

__rust_helper bool rust_helper_of_device_is_available(const struct device_node *device)
{
    return of_device_is_available(device);
}

__rust_helper struct platform_device * rust_helper_of_find_device_by_node(struct device_node *np)
{
    return of_find_device_by_node(np);
}

__rust_helper struct device_node * rust_helper_of_find_node_by_phandle(phandle handle)
{
    return of_find_node_by_phandle(handle);
}

__rust_helper struct spi_controller * rust_helper_of_find_spi_controller_by_node(struct device_node *node)
{
    return of_find_spi_controller_by_node(node);
}

__rust_helper struct device_node * rust_helper_of_get_next_parent(struct device_node *node)
{
    return of_get_next_parent(node);
}

__rust_helper void __iomem * rust_helper_of_io_request_and_map(struct device_node *device,
						  int index, const char *name)
{
    return of_io_request_and_map(device, index, name);
}

__rust_helper void __iomem * rust_helper_of_iomap(struct device_node *device, int index)
{
    return of_iomap(device, index);
}

__rust_helper const char * rust_helper_of_prop_next_string(const struct property *prop,
		const char *cur)
{
    return of_prop_next_string(prop, cur);
}

__rust_helper int rust_helper_of_property_read_string_helper(const struct device_node *np,
						 const char *propname,
						 const char **out_strs, size_t sz, int index)
{
    return of_property_read_string_helper(np, propname, out_strs, sz, index);
}

__rust_helper void rust_helper_pci_set_drvdata(struct pci_dev *pdev, void *data)
{
    pci_set_drvdata(pdev, data);
}

__rust_helper void rust_helper_percpu_ref_get(struct percpu_ref *ref)
{
    percpu_ref_get(ref);
}

__rust_helper void * rust_helper_phys_to_virt(unsigned long address)
{
    return phys_to_virt(address);
}

__rust_helper void * rust_helper_platform_get_drvdata(const struct platform_device *pdev)
{
    return platform_get_drvdata(pdev);
}

__rust_helper void rust_helper_pm_runtime_disable(struct device *dev)
{
    pm_runtime_disable(dev);
}

__rust_helper void rust_helper_pm_runtime_get_noresume(struct device *dev)
{
    pm_runtime_get_noresume(dev);
}

__rust_helper int rust_helper_pm_runtime_resume_and_get(struct device *dev)
{
    return pm_runtime_resume_and_get(dev);
}

__rust_helper int rust_helper_pm_runtime_set_active(struct device *dev)
{
    return pm_runtime_set_active(dev);
}

__rust_helper int rust_helper_regmap_set_bits(struct regmap *map,
				  unsigned int reg, unsigned int bits)
{
    return regmap_set_bits(map, reg, bits);
}

__rust_helper int rust_helper_regulator_count_voltages(struct regulator *regulator)
{
    return regulator_count_voltages(regulator);
}

__rust_helper int rust_helper_reset_control_assert(struct reset_control *rstc)
{
    return reset_control_assert(rstc);
}

__rust_helper bool rust_helper_schedule_delayed_work(struct delayed_work *dwork,
					 unsigned long delay)
{
    return schedule_delayed_work(dwork, delay);
}

__rust_helper ssize_t rust_helper_serdev_device_write(struct serdev_device *sdev,
					  const u8 *buf, size_t count,
					  unsigned long timeout)
{
    return serdev_device_write(sdev, buf, count, timeout);
}

__rust_helper int rust_helper_skb_pad(struct sk_buff *skb, int pad)
{
    return skb_pad(skb, pad);
}

__rust_helper struct regmap * rust_helper_syscon_node_to_regmap(struct device_node *np)
{
    return syscon_node_to_regmap(np);
}

__rust_helper struct regmap * rust_helper_syscon_regmap_lookup_by_compatible(const char *s)
{
    return syscon_regmap_lookup_by_compatible(s);
}

__rust_helper struct regmap * rust_helper_syscon_regmap_lookup_by_phandle(struct device_node *np,
					const char *property)
{
    return syscon_regmap_lookup_by_phandle(np, property);
}

__rust_helper void rust_helper_sysfs_remove_file(struct kobject *kobj,
				     const struct attribute *attr)
{
    sysfs_remove_file(kobj, attr);
}

__rust_helper unsigned long rust_helper_totalram_pages(void)
{
    return totalram_pages();
}

__rust_helper void rust_helper_xen_free_unpopulated_pages(unsigned int nr_pages,
		struct page **pages)
{
    xen_free_unpopulated_pages(nr_pages, pages);
}

__rust_helper void rust_helper_xfrm_state_put(struct xfrm_state *x)
{
    xfrm_state_put(x);
}

__rust_helper void rust_helper___raw_writew(u16 value, volatile void __iomem *addr)
{
    __raw_writew(value, addr);
}



__rust_helper int rust_helper_dev_pm_opp_get_opp_count(struct device *dev)
{
    return dev_pm_opp_get_opp_count(dev);
}

__rust_helper unsigned int rust_helper_dev_pm_opp_get_required_pstate(struct dev_pm_opp *opp,
					    unsigned int index)
{
    return dev_pm_opp_get_required_pstate(opp, index);
}


__rust_helper int rust_helper_devm_pwmchip_add(struct device *dev, struct pwm_chip *chip)
{
    return devm_pwmchip_add(dev, chip);
}

__rust_helper void rust_helper_dma_fence_put(struct dma_fence *fence)
{
    dma_fence_put(fence);
}

__rust_helper int rust_helper_enable_irq_wake(unsigned int irq)
{
    return enable_irq_wake(irq);
}

__rust_helper struct irq_chip * rust_helper_irq_desc_get_chip(struct irq_desc *desc)
{
    return irq_desc_get_chip(desc);
}

__rust_helper struct irq_domain * rust_helper_irq_domain_create_hierarchy(struct irq_domain *parent,
							     unsigned int flags, unsigned int size,
							     struct fwnode_handle *fwnode,
							     const struct irq_domain_ops *ops,
							     void *host_data)
{
    return irq_domain_create_hierarchy(parent, flags, size, fwnode, ops, host_data);
}

__rust_helper unsigned int rust_helper_irq_of_parse_and_map(struct device_node *dev,
						int index)
{
    return irq_of_parse_and_map(dev, index);
}

__rust_helper bool rust_helper_is_kernel_core_data(unsigned long addr)
{
    return is_kernel_core_data(addr);
}


__rust_helper unsigned int rust_helper_msi_get_virq(struct device *dev, unsigned int index)
{
    return msi_get_virq(dev, index);
}


__rust_helper unsigned int rust_helper_of_clk_get_parent_count(const struct device_node *np)
{
    return of_clk_get_parent_count(np);
}

__rust_helper struct device_node * rust_helper_of_cpu_device_node_get(int cpu)
{
    return of_cpu_device_node_get(cpu);
}

__rust_helper struct device_node * rust_helper_of_graph_get_endpoint_by_regs(const struct device_node *parent, int port_reg, int reg)
{
    return of_graph_get_endpoint_by_regs(parent, port_reg, reg);
}

__rust_helper struct nvmem_cell * rust_helper_of_nvmem_cell_get(struct device_node *np,
						   const char *id)
{
    return of_nvmem_cell_get(np, id);
}

__rust_helper void rust_helper_percpu_ref_kill(struct percpu_ref *ref)
{
    percpu_ref_kill(ref);
}

__rust_helper void rust_helper_pm_runtime_put_noidle(struct device *dev)
{
    pm_runtime_put_noidle(dev);
}

__rust_helper int rust_helper_pm_runtime_set_suspended(struct device *dev)
{
    return pm_runtime_set_suspended(dev);
}

__rust_helper bool rust_helper_pm_suspend_via_firmware(void)
{
    return pm_suspend_via_firmware();
}

__rust_helper int rust_helper_pwmchip_add(struct pwm_chip *chip)
{
    return pwmchip_add(chip);
}

__rust_helper int rust_helper_reset_control_deassert(struct reset_control *rstc)
{
    return reset_control_deassert(rstc);
}

__rust_helper struct dentry * rust_helper_securityfs_create_dir(const char *name,
						   struct dentry *parent)
{
    return securityfs_create_dir(name, parent);
}

__rust_helper int rust_helper_serdev_device_open(struct serdev_device *sdev)
{
    return serdev_device_open(sdev);
}

__rust_helper void rust_helper_spi_controller_put(struct spi_controller *ctlr)
{
    spi_controller_put(ctlr);
}

__rust_helper void rust_helper_timer_probe(void)
{
    timer_probe();
}


__rust_helper void rust_helper_chained_irq_enter(struct irq_chip *chip,
				     struct irq_desc *desc)
{
    chained_irq_enter(chip, desc);
}


__rust_helper void rust_helper_dev_pm_opp_put(struct dev_pm_opp *opp)
{
    dev_pm_opp_put(opp);
}


__rust_helper void rust_helper_dma_fence_set_error(struct dma_fence *fence,
				       int error)
{
    dma_fence_set_error(fence, error);
}

__rust_helper void rust_helper_eth_hw_addr_set(struct net_device *dev, const u8 *addr)
{
    eth_hw_addr_set(dev, addr);
}



__rust_helper int rust_helper_of_get_mac_address(struct device_node *np, u8 *mac)
{
    return of_get_mac_address(np, mac);
}

__rust_helper struct device_node * rust_helper_of_graph_get_remote_port(const struct device_node *node)
{
    return of_graph_get_remote_port(node);
}

__rust_helper void rust_helper_of_node_clear_flag(struct device_node *n, unsigned long flag)
{
    of_node_clear_flag(n, flag);
}

__rust_helper int rust_helper_of_overlay_fdt_apply(const void *overlay_fdt, u32 overlay_fdt_size,
				       int *ovcs_id, const struct device_node *target_base)
{
    return of_overlay_fdt_apply(overlay_fdt, overlay_fdt_size, ovcs_id, target_base);
}

__rust_helper int rust_helper_pwmchip_remove(struct pwm_chip *chip)
{
    return pwmchip_remove(chip);
}

__rust_helper struct dentry * rust_helper_securityfs_create_file(const char *name,
						    umode_t mode,
						    struct dentry *parent,
						    void *data,
						    const struct file_operations *fops)
{
    return securityfs_create_file(name, mode, parent, data, fops);
}

__rust_helper void rust_helper_serdev_device_close(struct serdev_device *sdev)
{
    serdev_device_close(sdev);
}


__rust_helper void rust_helper_chained_irq_exit(struct irq_chip *chip,
				    struct irq_desc *desc)
{
    chained_irq_exit(chip, desc);
}


__rust_helper int rust_helper_dev_pm_genpd_set_performance_state(struct device *dev,
						     unsigned int state)
{
    return dev_pm_genpd_set_performance_state(dev, state);
}




__rust_helper int rust_helper_of_overlay_remove(int *ovcs_id)
{
    return of_overlay_remove(ovcs_id);
}

__rust_helper void rust_helper_securityfs_remove(struct dentry *dentry)
{
    securityfs_remove(dentry);
}

__rust_helper void * rust_helper_serdev_device_get_drvdata(const struct serdev_device *serdev)
{
    return serdev_device_get_drvdata(serdev);
}

__rust_helper struct clk_hw * rust_helper___clk_get_hw(struct clk *clk)
{
    return __clk_get_hw(clk);
}






__rust_helper int rust_helper_skb_tailroom(const struct sk_buff *skb)
{
    return skb_tailroom(skb);
}






__rust_helper void rust_helper_skb_put_u8(struct sk_buff *skb, u8 val)
{
    skb_put_u8(skb, val);
}


__rust_helper u32 rust_helper___raw_readl(const volatile void __iomem *addr)
{
    return __raw_readl(addr);
}

__rust_helper u16 rust_helper___raw_readw(const volatile void __iomem *addr)
{
    return __raw_readw(addr);
}


__rust_helper void * rust_helper_net_generic(const struct net *net, unsigned int id)
{
    return net_generic(net, id);
}

__rust_helper struct spi_controller * rust_helper_devm_spi_alloc_host(struct device *dev,
							 unsigned int size)
{
    return devm_spi_alloc_host(dev, size);
}

__rust_helper const char * rust_helper_dmi_get_system_info(int field)
{
    return dmi_get_system_info(field);
}

__rust_helper struct proc_dir_entry * rust_helper_proc_mkdir(const char *name,
	struct proc_dir_entry *parent)
{
    return proc_mkdir(name, parent);
}

__rust_helper void rust_helper_irqchip_init(void)
{
    irqchip_init();
}


__rust_helper void rust_helper___iowrite32_copy(void __iomem *to, const void *from,
				    size_t count)
{
    __iowrite32_copy(to, from, count);
}

__rust_helper int rust_helper___init_srcu_struct(struct srcu_struct *ssp, const char *name,
				     struct lock_class_key *key)
{
    return __init_srcu_struct(ssp, name, key);
}

__rust_helper struct gpio_device * rust_helper_gpio_device_find_by_fwnode(const struct fwnode_handle *fwnode)
{
    return gpio_device_find_by_fwnode(fwnode);
}

__rust_helper void * rust_helper_of_irq_find_parent(struct device_node *child)
{
    return of_irq_find_parent(child);
}


__rust_helper struct gpio_desc * rust_helper_devm_fwnode_gpiod_get_index(struct device *dev,
					      struct fwnode_handle *fwnode,
					      const char *con_id, int index,
					      enum gpiod_flags flags,
					      const char *label)
{
    return devm_fwnode_gpiod_get_index(dev, fwnode, con_id, index, flags, label);
}

__rust_helper int rust_helper_gpiod_set_value_cansleep(struct gpio_desc *desc, int value)
{
    return gpiod_set_value_cansleep(desc, value);
}


__rust_helper void * rust_helper_spi_get_drvdata(const struct spi_device *spi)
{
    return spi_get_drvdata(spi);
}

__rust_helper struct sk_buff * rust_helper___dev_alloc_skb(unsigned int length,
					      gfp_t gfp_mask)
{
    return __dev_alloc_skb(length, gfp_mask);
}

__rust_helper u64 rust_helper_ioread64_lo_hi(const void __iomem *addr)
{
    return ioread64_lo_hi(addr);
}

__rust_helper void rust_helper_spi_message_init(struct spi_message *m)
{
    spi_message_init(m);
}

__rust_helper bool rust_helper_efi_enabled(int feature)
{
    return efi_enabled(feature);
}

__rust_helper struct regmap * rust_helper_syscon_regmap_lookup_by_phandle_args(struct device_node *np,
					const char *property,
					int arg_count,
					unsigned int *out_args)
{
    return syscon_regmap_lookup_by_phandle_args(np, property, arg_count, out_args);
}


__rust_helper size_t rust_helper_serdev_controller_receive_buf(struct serdev_controller *ctrl,
						   const u8 *data,
						   size_t count)
{
    return serdev_controller_receive_buf(ctrl, data, count);
}

__rust_helper struct msi_desc * rust_helper_msi_first_desc(struct device *dev,
					      enum msi_desc_filter filter)
{
    return msi_first_desc(dev, filter);
}

__rust_helper struct device_node * rust_helper_of_nvmem_layout_get_container(struct nvmem_device *nvmem)
{
    return of_nvmem_layout_get_container(nvmem);
}

__rust_helper int rust_helper_pinctrl_select_state(struct pinctrl *p,
				       struct pinctrl_state *s)
{
    return pinctrl_select_state(p, s);
}

__rust_helper int rust_helper_reset_control_reset(struct reset_control *rstc)
{
    return reset_control_reset(rstc);
}

__rust_helper struct device_node * rust_helper_of_graph_get_remote_node(const struct device_node *node,
					u32 port, u32 endpoint)
{
    return of_graph_get_remote_node(node, port, endpoint);
}

__rust_helper void * rust_helper_drmm_kzalloc(struct drm_device *dev, size_t size, gfp_t gfp)
{
    return drmm_kzalloc(dev, size, gfp);
}


__rust_helper int rust_helper_gpiod_get_value_cansleep(const struct gpio_desc *desc)
{
    return gpiod_get_value_cansleep(desc);
}

__rust_helper int rust_helper_gpiod_set_raw_value(struct gpio_desc *desc, int value)
{
    return gpiod_set_raw_value(desc, value);
}

__rust_helper u8 rust_helper_tegra_get_chip_id(void)
{
    return tegra_get_chip_id();
}

__rust_helper void rust_helper_qdisc_qstats_drop(struct Qdisc *sch)
{
    qdisc_qstats_drop(sch);
}

__rust_helper int rust_helper___pskb_trim(struct sk_buff *skb, unsigned int len)
{
    return __pskb_trim(skb, len);
}

__rust_helper u32 rust_helper_crc32(u32 crc, const void *p, size_t len)
{
    return crc32(crc, p, len);
}

__rust_helper struct proc_dir_entry * rust_helper_proc_symlink(const char *name,
		struct proc_dir_entry *parent,const char *dest)
{
    return proc_symlink(name, parent, dest);
}

__rust_helper int rust_helper_gpio_request(unsigned gpio, const char *label)
{
    return gpio_request(gpio, label);
}

__rust_helper u8 rust_helper___raw_readb(const volatile void __iomem *addr)
{
    return __raw_readb(addr);
}

__rust_helper struct pt_regs * rust_helper_get_irq_regs(void)
{
    return get_irq_regs();
}

__rust_helper int rust_helper_register_intc_userimask(unsigned long addr)
{
    return register_intc_userimask(addr);
}

__rust_helper dma_addr_t rust_helper_dma_range_map_max(const struct bus_dma_region *map)
{
    return dma_range_map_max(map);
}

__rust_helper void rust_helper_flush_cache_all(void)
{
    flush_cache_all();
}

__rust_helper void * rust_helper_irq_get_chip_data(unsigned int irq)
{
    return irq_get_chip_data(irq);
}

__rust_helper int rust_helper_phy_write(struct phy_device *phydev, u32 regnum, u16 val)
{
    return phy_write(phydev, regnum, val);
}

__rust_helper int rust_helper_of_platform_default_populate(struct device_node *root,
					       const struct of_dev_auxdata *lookup,
					       struct device *parent)
{
    return of_platform_default_populate(root, lookup, parent);
}


__rust_helper int rust_helper_ksys_fadvise64_64(int fd, loff_t offset, loff_t len,
				    int advice)
{
    return ksys_fadvise64_64(fd, offset, len, advice);
}

__rust_helper int rust_helper_clocksource_register_hz(struct clocksource *cs, u32 hz)
{
    return clocksource_register_hz(cs, hz);
}

__rust_helper void rust_helper_set_tsk_thread_flag(struct task_struct *tsk, int flag)
{
    set_tsk_thread_flag(tsk, flag);
}

__rust_helper int __must_check rust_helper_mmap_read_lock_killable(struct mm_struct *mm)
{
    return mmap_read_lock_killable(mm);
}

__rust_helper bool rust_helper_of_node_is_type(const struct device_node *np, const char *type)
{
    return of_node_is_type(np, type);
}

__rust_helper void rust_helper_irqd_set_trigger_type(struct irq_data *d, u32 type)
{
    irqd_set_trigger_type(d, type);
}



__rust_helper struct new_utsname * rust_helper_init_utsname(void)
{
    return init_utsname();
}

__rust_helper unsigned long rust_helper_mfn_to_pfn(unsigned long mfn)
{
    return mfn_to_pfn(mfn);
}

__rust_helper void rust_helper_mce_save_apei_thr_limit(u32 thr_limit)
{
    mce_save_apei_thr_limit(thr_limit);
}

__rust_helper u64 rust_helper_native_read_msr(u32 msr)
{
    return native_read_msr(msr);
}

__rust_helper u64 rust_helper___raw_readq(const volatile void __iomem *addr)
{
    return __raw_readq(addr);
}

__rust_helper int rust_helper_gpio_request_one(unsigned gpio,
					unsigned long flags, const char *label)
{
    return gpio_request_one(gpio, flags, label);
}

__rust_helper void * rust_helper_kmap_local_pfn(unsigned long pfn)
{
    return kmap_local_pfn(pfn);
}

__rust_helper void rust_helper_swiotlb_init(bool addressing_limited, unsigned int flags)
{
    swiotlb_init(addressing_limited, flags);
}

__rust_helper void rust_helper_smp_send_stop(void)
{
    smp_send_stop();
}

__rust_helper void rust_helper_bpf_prog_inc(struct bpf_prog *prog)
{
    bpf_prog_inc(prog);
}

__rust_helper void rust_helper_bpf_link_put(struct bpf_link *link)
{
    bpf_link_put(link);
}

__rust_helper struct key * rust_helper_request_key(struct key_type *type,
				      const char *description,
				      const char *callout_info)
{
    return request_key(type, description, callout_info);
}

__rust_helper struct new_utsname * rust_helper_utsname(void)
{
    return utsname();
}
