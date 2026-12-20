NIWOE login: the service is not enabled by the package. To use it
(greetd takes VT 1, so its getty has to go; seatd stays off, elogind
manages the seat):

  rm /var/service/agetty-tty1
  ln -s /etc/sv/niwoe-greetd /var/service/

Fallback to tuigreet: see /etc/niwoe/greetd/config.toml.
