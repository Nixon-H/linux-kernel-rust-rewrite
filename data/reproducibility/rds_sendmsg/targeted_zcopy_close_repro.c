#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <unistd.h>

#ifndef SOL_RDS
#define SOL_RDS 276
#endif
#ifndef RDS_CMSG_ZCOPY_COOKIE
#define RDS_CMSG_ZCOPY_COOKIE 12
#endif

static char payload[111];
static int recv_fd;
static volatile int recv_started;

static void *recv_worker(void *arg)
{
    (void)arg;
    struct mmsghdr msgs[2];
    memset(msgs, 0, sizeof(msgs));
    recv_started = 1;
    recvmmsg(recv_fd, msgs, 2, MSG_WAITFORONE, NULL);
    return NULL;
}

int main(int argc, char **argv)
{
    int failures = 0;

    setvbuf(stdout, NULL, _IONBF, 0);
    printf("targeted-rds-zcopy-start\n");

    int iterations = argc > 2 ? atoi(argv[2]) : 3000;

    for (int iter = 0; iter < iterations; iter++) {
        int fd = socket(AF_RDS, SOCK_SEQPACKET, 0);
        if (fd < 0) {
            failures++;
            continue;
        }

        int one = 1;
        if (setsockopt(fd, SOL_SOCKET, SO_ZEROCOPY, &one, sizeof(one)) && iter == 0)
            printf("setsockopt error %d\n", errno);

        struct sockaddr_in addr;
        memset(&addr, 0, sizeof(addr));
        addr.sin_family = AF_INET;
        addr.sin_port = htons(0x4e21 + (argc > 1 ? atoi(argv[1]) : 0));
        addr.sin_addr.s_addr = htonl(0xac1414aa); /* 172.20.20.170 */
        if (bind(fd, (struct sockaddr *)&addr, sizeof(addr)) && iter == 0)
            printf("bind error %d\n", errno);

        struct iovec iov = { .iov_base = payload, .iov_len = sizeof(payload) };
        unsigned char control[CMSG_SPACE(sizeof(unsigned int))];
        memset(control, 0, sizeof(control));
        struct msghdr msg;
        memset(&msg, 0, sizeof(msg));
        msg.msg_name = &addr;
        msg.msg_namelen = sizeof(addr);
        msg.msg_iov = &iov;
        msg.msg_iovlen = 1;
        msg.msg_control = control;
        msg.msg_controllen = sizeof(control);
        struct cmsghdr *cmsg = CMSG_FIRSTHDR(&msg);
        cmsg->cmsg_len = CMSG_LEN(sizeof(unsigned int));
        cmsg->cmsg_level = SOL_RDS;
        cmsg->cmsg_type = RDS_CMSG_ZCOPY_COOKIE;
        *(unsigned int *)CMSG_DATA(cmsg) = 0x42;
        msg.msg_controllen = cmsg->cmsg_len;

        ssize_t ret = sendmsg(fd, &msg, MSG_ZEROCOPY);
        if (ret < 0) {
            if (iter == 0)
                printf("sendmsg iter 0 error %d\n", errno);
            failures++;
        } else if (iter == 0) {
            printf("sendmsg iter 0 ret %zd\n", ret);
        }

        if (ret >= 0) {
            recv_fd = fd;
            recv_started = 0;
            pthread_t th;
            if (pthread_create(&th, NULL, recv_worker, NULL) == 0) {
                while (!recv_started)
                    ;
                pthread_join(th, NULL);
            }
        }
        close(fd);
    }

    printf("targeted-rds-zcopy-complete failures=%d\n", failures);
    return 0;
}
