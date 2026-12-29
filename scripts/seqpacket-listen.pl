#!/usr/bin/perl
# Play AppLoad's end of the socket for scripts/test-entry.sh: listen on a SOCK_SEQPACKET socket,
# accept one connection, write the pid of the peer (the backend) to a file, and hold the
# connection open until this process is killed.
use strict;
use warnings;
use Socket;

my ($path, $pidfile) = @ARGV;
die "usage: $0 <socket> <pidfile>\n" unless defined $pidfile;
unlink $path;
socket(my $listener, AF_UNIX, SOCK_SEQPACKET, 0) or die "socket: $!";
bind($listener, sockaddr_un($path)) or die "bind: $!";
listen($listener, 1) or die "listen: $!";
accept(my $conn, $listener) or die "accept: $!";
my ($pid) = unpack('iII', getsockopt($conn, SOL_SOCKET, SO_PEERCRED));
open(my $out, '>', "$pidfile.tmp") or die "pidfile: $!";
print $out "$pid\n";
close $out;
rename "$pidfile.tmp", $pidfile or die "rename: $!";
sleep 3600;
