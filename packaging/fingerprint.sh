#!/bin/sh
# packaging/fingerprint.sh: xbps' fingerprint of an RSA public key.
#
#   fingerprint.sh < public-key.pem
#   fingerprint.sh packaging/keys/niwoe-repo.plist
#
# xbps names a trusted key /var/db/xbps/keys/<fingerprint>.plist and shows
# the fingerprint when it asks to import it. It is the MD5 fingerprint of
# the key in SSH form (xbps lib/pubkey2fp.c), so ssh-keygen computes it.
set -eu

if [ $# -gt 0 ]; then
    sed -n 's:.*<data>\(.*\)</data>.*:\1:p' "$1" | base64 -d
else
    cat
fi | ssh-keygen -i -m PKCS8 -f /dev/stdin | ssh-keygen -l -E md5 -f - |
    sed -n 's/^[0-9]* MD5:\([0-9a-f:]*\) .*/\1/p'
