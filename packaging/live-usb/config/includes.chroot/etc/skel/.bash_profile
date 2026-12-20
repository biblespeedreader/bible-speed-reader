# Bible Speed Reader Live: tty1 opens the Bible app (and its menu when it's closed).
if [ "$(tty)" = /dev/tty1 ]; then
  exec /usr/local/bin/bsr-session
fi
