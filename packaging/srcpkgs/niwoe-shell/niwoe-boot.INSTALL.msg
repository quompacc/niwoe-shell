NIWOE boot: files of other packages are not changed. To switch the
splash and the silent start on (examples in /usr/share/examples/niwoe-boot):

  cp /usr/share/examples/niwoe-boot/plymouthd.conf /etc/plymouth/
  dracut --force                     # the theme has to be in the initramfs
  # lines of grub-default.cfg into /etc/default/grub, then:
  update-grub
  grub-editenv /boot/grub/grubenv set boot_success=1
  # append rc.conf.niwoe to /etc/rc.conf

/etc/grub.d/05_niwoe takes effect at the next update-grub, which also runs
on every kernel update: from then on the menu stays hidden only after a
start that reached the NIWOE login. Enable the niwoe-greetd service first,
or the menu shows for 10 seconds on every start.
