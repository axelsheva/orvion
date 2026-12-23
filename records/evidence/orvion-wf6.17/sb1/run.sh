set -e
cd "$(dirname "$0")"
curl -sSf -o img https://cloud-images.ubuntu.com/releases/noble/release-20261213/ubuntu-24.04-server-cloudimg-amd64.img
echo "ce8aacfc51dca2628edf87901336f21d0443bb9961d8523e727f33d76c2c77e2  img" | shasum -a 256 -c
qemu-img resize -q img 12G
qemu-system-x86_64 -machine q35 -accel tcg,thread=multi -cpu max -smp 4 -m 4096 -display none -monitor none -serial file:serial.log \
 -drive file=img,if=virtio,format=qcow2 -drive file=seed.iso,if=virtio,format=raw,readonly=on -nic user,model=virtio-net-pci & P=$!
for i in $(seq 1 360); do sleep 10; kill -0 $P 2>/dev/null || break; done
kill $P 2>/dev/null || true
grep -a "SB1" serial.log
