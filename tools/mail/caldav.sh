#!/bin/sh
# The calendar and contacts test of niwoe-mail against a real server (Radicale) that runs
# only for this, with made-up appointments. NIWOE_RADICALE names its python
# when it is not the system's.
set -eu
cd "$(dirname "$0")/../.."
python=${NIWOE_RADICALE:-python3}
dir=$(mktemp -d)
server=
pictures=
trap '[ -z "$server" ] || kill "$server"; [ -z "$pictures" ] || kill "$pictures"; rm -rf "$dir"' EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost \
    -addext subjectAltName=DNS:localhost -keyout "$dir/key" -out "$dir/cert" 2>/dev/null
printf '%s\n' 'erika:ge"h:eim\' >"$dir/users"
cat >"$dir/config" <<EOF
[server]
hosts = localhost:5232
ssl = True
certificate = $dir/cert
key = $dir/key
[auth]
type = htpasswd
htpasswd_filename = $dir/users
htpasswd_encryption = plain
delay = 0
[storage]
filesystem_folder = $dir/data
EOF
home=$dir/data/collection-root/erika/home
write=$dir/data/collection-root/erika/write
mkdir -p "$home" "$write" "$dir/data/collection-root/erika/people"
echo '{"tag": "VCALENDAR", "D:displayname": "Privat", "ICAL:calendar-color": "#ff2d55ff"}' >"$home/.Radicale.props"
echo '{"tag": "VCALENDAR", "D:displayname": "Schreiben"}' >"$write/.Radicale.props"
echo '{"tag": "VADDRESSBOOK"}' >"$dir/data/collection-root/erika/people/.Radicale.props"
n=1
while [ $n -le 120 ]; do
    printf 'BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:x\r\nBEGIN:VEVENT\r\nUID:%s\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:2026%02d%02dT080000Z\r\nDURATION:PT1H\r\nSUMMARY:Probe & <%s>\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n' \
        $n $((n % 12 + 1)) $((n % 28 + 1)) $n >"$home/a b&$n.ics"
    n=$((n + 1))
done
inside='PHOTO;ENCODING=b;TYPE=PNG:iVBORw0KGgoAAAANSUhEUgAAAAIAAAACAQMAAABIeJ9nAAAAIGNIUk0AAHomAACAhAAA+gAAAIDoAAB1MAAA6mAAADqYAAAXcJy6UTwAAAADUExURf8AABniCTcAAAAHdElNRQfqDB8SHR01SU9XAAAAJXRFWHRkYXRlOmNyZWF0ZQAyMDI2LTEyLTMxVDE4OjI5OjI5KzAwOjAwJoQpbgAAACV0RVh0ZGF0ZTptb2RpZnkAMjAyNi0xMi0zMVQxODoyOToyOSswMDowMFfZkdIAAAAodEVYdGRhdGU6dGltZXN0YW1wADIwMjYtMTItMzFUMTg6Mjk6MjkrMDA6MDAAzLANAAAADElEQVQI12NgYGAAAAAEAAEnNCcKAAAAAElFTkSuQmCC'
for i in 1 2 3 4; do
    photo=$inside
    # The way of iCloud: on another server, and only with the password.
    [ $i != 4 ] || photo='PHOTO;X-ABCROP-RECTANGLE=ABClipRect_1&0&0&1&1&x;TYPE=PNG;VALUE=uri:https://localhost:5233/4'
    [ $i != 3 ] || photo='PHOTO;VALUE=uri:https://probe.example/3.jpg'
    printf 'BEGIN:VCARD\r\nVERSION:3.0\r\nUID:p%s\r\nFN:Probe %s\r\nN:%s;Probe;;;\r\nEMAIL:p%s@probe.example\r\n%s\r\nEND:VCARD\r\n' \
        $i $i $i $i "$photo" >"$dir/data/collection-root/erika/people/p$i.vcf"
done
"$python" -m radicale --config "$dir/config" >"$dir/log" 2>&1 &
server=$!
cat >"$dir/pictures.py" <<'EOF'
import base64, http.server, ssl, sys
where, png = sys.argv[1:]
want = "Basic " + base64.b64encode(b'erika:ge"h:eim\\').decode()
class Pictures(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        good = self.headers.get("Authorization") == want
        self.send_response(200 if good else 401)
        data = base64.b64decode(png) if good else b""
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
server = http.server.HTTPServer(("localhost", 5233), Pictures)
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
tls.load_cert_chain(where + "/cert", where + "/key")
server.socket = tls.wrap_socket(server.socket, server_side=True)
server.serve_forever()
EOF
"$python" "$dir/pictures.py" "$dir" "${inside##*:}" 2>>"$dir/log" &
pictures=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do
    curl -s --cacert "$dir/cert" https://localhost:5232/ >/dev/null && break
    sleep 0.5
done
export CURL_CA_BUNDLE="$dir/cert" NIWOE_TEST_CALDAV=https://localhost:5232/
export NIWOE_TEST_CALDAV_CHANGE="rm '$home/a b&7.ics'; sed -i s/Probe/Neu/ '$home/a b&8.ics'"
cargo test --locked -p niwoe-mail --lib -- --ignored --test-threads=1 a_real_server || {
    tail -n 30 "$dir/log"
    exit 1
}
