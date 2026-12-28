#!/bin/sh
# Reads a Chessnut Air on the reMarkable 2 for about 12 seconds and lights six squares.
# Needs KOReader (for its LuaJIT). Run from the computer: ssh root@<tablet> sh -s < docs/chessnut-air-probe.sh
R=/sys/devices/soc0/soc/30800000.aips-bus/30b20000.usb/ci_hdrc.0/role; T=/tmp/pc-usb.lua
trap 'echo gadget > $R; rm -f $T; sleep 1; echo restored: $(cat $R)' EXIT
trap 'exit 1' HUP INT TERM
cat > $T <<'LUA'
local ffi=require'ffi'; local bit=require'bit'
ffi.cdef[[int open(const char*,int,...); int close(int); int ioctl(int,unsigned long,...); int usleep(unsigned); char*strerror(int);
struct bulk{unsigned ep,len,timeout; void*data;}; struct ictl{int ifno,code; void*data;};
struct ctrl{uint8_t rt,rq; uint16_t val,idx,len; uint32_t timeout; void*data;};]]
io.stdout:setvbuf'no'
local C=ffi.C; local dev,epin,epout=arg[1],tonumber(arg[2]),tonumber(arg[3])
local fd=C.open(dev,2); assert(fd>=0,'open failed')
local function err() return ffi.string(C.strerror(ffi.errno())) end
local ic=ffi.new('struct ictl',0,0x5516,nil); print('detach usbhid',C.ioctl(fd,0xC00C5512,ic))
local ifn=ffi.new('unsigned[1]',0); local r=C.ioctl(fd,0x8004550F,ifn); print('claim',r,r<0 and err() or '')
local function send(name,t) local b=ffi.new('uint8_t[?]',#t,t); local r
  if epout then r=C.ioctl(fd,0xC0105502,ffi.new('struct bulk',epout,#t,500,b)) else r=C.ioctl(fd,0xC0105500,ffi.new('struct ctrl',0x21,9,0x200+t[1],0,#t,500,b)) end
  print(name,r,r<0 and err() or '') end
local P={[0]='','q','k','b','p','n','R','P','r','B','N','Q','K'}
local buf=ffi.new'uint8_t[64]'; local n,last,bat=0
local function run(ms) local t=os.time(); while os.time()-t<ms do
  local r=C.ioctl(fd,0xC0105502,ffi.new('struct bulk',epin,64,200,buf))
  if r>=34 and buf[0]==1 then n=n+1; local f=''
    for y=0,7 do local e=0; for c=7,0,-1 do local b=buf[math.floor((y*8+c)/2)+2]; local v=c%2==0 and bit.band(b,15) or bit.rshift(b,4); local s=P[v] or '?'
      if s=='' then e=e+1 else if e>0 then f=f..e e=0 end f=f..s end end; if e>0 then f=f..e end; if y<7 then f=f..'/' end end
    if f~=last then print('FEN',f); last=f end
  elseif r>0 and buf[0]==0x2a and not bat then bat=true; print('battery '..bit.band(buf[2],127)..'% charging '..tostring(buf[2]>127)) end end end
send('stream',{0x21,1,0}); run(4); send('battery',{0x29,1,0}); run(1)
send('LED on',{0x0a,8,0x81,0,0,0x18,0x18,0,0,0x81}); run(6); send('LED off',{0x0a,8,0,0,0,0,0,0,0,0}); run(1)
print('position reports',n)
C.ioctl(fd,0x80045510,ifn); ic.code=0x5517; C.ioctl(fd,0xC00C5512,ic); C.close(fd)
LUA
L=$(find /home/root/xovi/exthome/appload/koreader /home/root/koreader /opt/koreader -name luajit -type f 2>/dev/null | head -n 1); echo "luajit: $L"
[ -n "$L" ] || exit 3
echo host > $R; D=; for i in 1 2 3 4 5 6; do sleep 1; for d in /sys/bus/usb/devices/*; do [ "$(cat $d/idVendor 2>/dev/null)" = 2d80 ] && D=$d; done; [ -n "$D" ] && break; done
[ -n "$D" ] || { echo "board not found"; exit 4; }
sleep 1; for e in $D/*:1.0/ep_*; do echo "$(basename $e) dir=$(cat $e/direction) type=$(cat $e/type) max=$(cat $e/wMaxPacketSize)"; case $(cat $e/direction) in in) I=0x$(cat $e/bEndpointAddress);; out) O=0x$(cat $e/bEndpointAddress);; esac; done
N=$(printf '/dev/bus/usb/%03d/%03d' $(cat $D/busnum) $(cat $D/devnum)); echo "$N in=$I out=$O maxpower=$(cat $D/bMaxPower)"
cd $(dirname $L) && ./luajit $T $N $I $O
