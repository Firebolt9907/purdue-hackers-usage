#!/bin/sh
# Builds and installs phtt-server on the Purdue Hackers server. Run as the p-tokens project
# account from a checkout, for example:
#   sudo -u p-tokens sh -c 'cd /proj/tokens/src && sh deploy/phack.sh'
# It needs rustup in /proj/tokens and `loginctl enable-linger p-tokens`.
set -eu

root=/proj/tokens
repo=$(cd "$(dirname "$0")/.." && pwd)
export PATH="$root/.cargo/bin:$PATH"
export XDG_RUNTIME_DIR="/run/user/$(id -u)"

cd "$repo"
cargo build --release --locked -p phtt-server
mkdir -p "$root/bin" "$root/data" "$HOME/.config/systemd/user"
install -m 755 target/release/phtt-server "$root/bin/phtt-server.new"
mv "$root/bin/phtt-server.new" "$root/bin/phtt-server"
install -m 644 deploy/phtt-server.service "$HOME/.config/systemd/user/phtt-server.service"
systemctl --user daemon-reload
systemctl --user enable phtt-server.service
systemctl --user restart phtt-server.service
sleep 1
systemctl --user --no-pager --lines=5 status phtt-server.service
curl -fsS http://127.0.0.1:18787/healthz
printf '\n'
