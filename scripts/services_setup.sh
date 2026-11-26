#!/bin/bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
IP=${WPD_IP:-}
[ -n "$IP" ] || IP=$("$ROOT/scripts/wifi_find.sh" --ip-only)

tar -C "$ROOT" -cf - scripts/services_ctl.sh scripts/power_button.py \
    scripts/display_dashboard.py scripts/terminal_ui.py config/services config/compose \
    scripts/vps_boot.sh scripts/vps_self_setup.sh \
| ssh -F /dev/null -o BatchMode=yes "root@$IP" '
    set -e
    tmp=/tmp/cyore-services-setup
    mkdir -p "$tmp"
    tar -C "$tmp" -xf -
    chroot /mnt/vps /sbin/apk add caddy curl redis
    mkdir -p /mnt/vps/opt/cyore /mnt/vps/opt/cyore/compose \
        /mnt/vps/etc/cyore/services.d /mnt/vps/etc/caddy \
        /mnt/vps/srv/cyore-demo /mnt/vps/var/lib/caddy /mnt/vps/var/log/caddy
    mkdir -p /mnt/vps/var/lib/redis
    chroot /mnt/vps /bin/sh -c 'id redis >/dev/null 2>&1 && chown -R redis:redis /var/lib/redis || true'
    cp "$tmp/scripts/services_ctl.sh" /mnt/vps/opt/cyore/services
    cp "$tmp/scripts/power_button.py" /mnt/vps/opt/cyore/power_button.py
    cp "$tmp/scripts/display_dashboard.py" /mnt/vps/opt/cyore/display_dashboard.py
    cp "$tmp/scripts/terminal_ui.py" /mnt/vps/opt/cyore/terminal_ui.py
    cp "$tmp/config/compose/cyore-compose.yml" /mnt/vps/opt/cyore/compose/
    cp "$tmp/config/services/"*.conf /mnt/vps/etc/cyore/services.d/
    cp "$tmp/config/services/Caddyfile" /mnt/vps/etc/caddy/Caddyfile
    cp "$tmp/config/services/index.html" /mnt/vps/srv/cyore-demo/index.html
    chmod 755 /mnt/vps/opt/cyore/services /mnt/vps/opt/cyore/power_button.py \
        /mnt/vps/opt/cyore/display_dashboard.py
    chmod 755 /mnt/vps/opt/cyore/terminal_ui.py
    # Keep a complete canonical copy on SD so vps_boot can self-repair the
    # mounted VPS without requiring WiFi/SSH after a reboot.
    rm -rf /mnt/sd/vps/cyore-services
    mkdir -p /mnt/sd/vps/cyore-services/services /mnt/sd/vps/cyore-services/compose
    cp "$tmp/scripts/services_ctl.sh" /mnt/sd/vps/cyore-services/services_ctl.sh
    cp "$tmp/scripts/power_button.py" /mnt/sd/vps/cyore-services/power_button.py
    cp "$tmp/scripts/display_dashboard.py" /mnt/sd/vps/cyore-services/display_dashboard.py
    cp "$tmp/scripts/terminal_ui.py" /mnt/sd/vps/cyore-services/terminal_ui.py
    cp "$tmp/config/services/"*.conf /mnt/sd/vps/cyore-services/services/
    cp "$tmp/config/compose/"* /mnt/sd/vps/cyore-services/compose/ 2>/dev/null || true
    chmod 755 /mnt/sd/vps/cyore-services/services_ctl.sh /mnt/sd/vps/cyore-services/*.py
    cp "$tmp/scripts/vps_self_setup.sh" /mnt/sd/vps/vps_self_setup.sh
    chmod 755 /mnt/sd/vps/vps_self_setup.sh
    # Keep the boot hook on the persistent SD payload in sync.  Otherwise a
    # reboot can execute an older volatile setup and appear to erase services.
    cp "$tmp/scripts/vps_boot.sh" /mnt/sd/vps/boot.sh
    chmod 755 /mnt/sd/vps/boot.sh
cat > /mnt/vps/opt/cyore/start.sh <<"EOF"
#!/bin/sh
# Start all persistent services; services_ctl excludes the opt-in terminal.
exec /opt/cyore/services up
EOF
    chmod 755 /mnt/vps/opt/cyore/start.sh
    chroot /mnt/vps /usr/sbin/caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile
    chroot /mnt/vps /opt/cyore/services down
    chroot /mnt/vps /opt/cyore/services up
    chroot /mnt/vps /opt/cyore/services status
    chroot /mnt/vps /usr/bin/curl --max-time 5 -fsS http://127.0.0.1/ | grep -q "Cyore VPS is online"
'
curl --max-time 5 -fsS "http://$IP/" | grep -q "Cyore VPS is online"
echo "Native service stack passed local and LAN HTTP tests: http://$IP/"
