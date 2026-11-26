#!/bin/sh
# Idempotent on-tablet repair for the persistent VPS service stack.
# This runs from vps_boot.sh after /mnt/vps is mounted.  The canonical bundle
# on the SD card lets a reboot repair missing/partial files without SSH.
set -u
SD=/mnt/sd/vps/cyore-services
ROOT=/mnt/vps

[ -d "$SD" ] || exit 0
mkdir -p "$ROOT/opt/cyore" "$ROOT/etc/cyore/services.d" \
    "$ROOT/opt/cyore/compose"
[ -f "$SD/services_ctl.sh" ] && cp "$SD/services_ctl.sh" "$ROOT/opt/cyore/services"
for f in power_button.py display_dashboard.py terminal_ui.py; do
    [ -f "$SD/$f" ] && cp "$SD/$f" "$ROOT/opt/cyore/$f"
done
[ -d "$SD/services" ] && cp "$SD/services/"*.conf "$ROOT/etc/cyore/services.d/" 2>/dev/null || true
[ -f "$SD/compose/cyore-compose.yml" ] && cp "$SD/compose/cyore-compose.yml" "$ROOT/opt/cyore/compose/"
cat > "$ROOT/opt/cyore/start.sh" <<'EOF'
#!/bin/sh
# Start all persistent services; services_ctl excludes the opt-in terminal.
exec /opt/cyore/services up
EOF
chmod 755 "$ROOT/opt/cyore/services" "$ROOT/opt/cyore/start.sh" \
    "$ROOT/opt/cyore/"*.py 2>/dev/null || true
touch "$ROOT/var/.cyore-services-ready"
exit 0
