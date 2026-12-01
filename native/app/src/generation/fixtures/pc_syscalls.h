/* Intercept every socket/clock effect reached by the transport fixtures. */
#ifndef PC_SYSCALLS_H
#define PC_SYSCALLS_H
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
int pc_fake_send(SOCKET,const char *,int,int);
int pc_fake_recv(SOCKET,char *,int,int);
int pc_fake_select(int,fd_set *,fd_set *,fd_set *,const struct timeval *);
int pc_fake_close(SOCKET);
int pc_fake_error(void);
BOOL pc_fake_counter(LARGE_INTEGER *);
SOCKET pc_forbidden_socket(int,int,int);
int pc_forbidden_connect(SOCKET,const struct sockaddr *,int);
#define send pc_fake_send
#define recv pc_fake_recv
#define select pc_fake_select
#define closesocket pc_fake_close
#define WSAGetLastError pc_fake_error
#define QueryPerformanceCounter pc_fake_counter
#define socket pc_forbidden_socket
#define connect pc_forbidden_connect
#endif
