"""Что теряет машина 1. На приёмнике: python3 loss.py take ПОРТ. На отправителе: python3 loss.py send АДРЕС ПОРТ
Поток UDP заданного темпа и размера, затем TCP с разным сегментом. UDP идёт мимо TCP и его склейки пакетов."""
import json, os, socket, struct, sys, time


def take(port):
    udp, tcp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), socket.create_server(("", port))
    udp.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4 << 20)
    udp.bind(("", port + 1))
    udp.settimeout(1)
    while True:  # каждый опыт отправитель начинает и заканчивает по TCP
        conn, _ = tcp.accept()
        with conn:
            if conn.recv(1) == b"T":
                total, start = 0, time.monotonic()
                while piece := conn.recv(1 << 20):
                    total += len(piece)
                conn.sendall(json.dumps([total, time.monotonic() - start]).encode())
                continue
            conn.sendall(b"+")
            got = 0
            while True:
                try:
                    got += len(udp.recv(2048)) > 0
                except socket.timeout:
                    break
            conn.sendall(json.dumps(got).encode())


def send(host, port):
    for size in (900, 1400):
        for mbit in (10, 40, 80):
            with socket.create_connection((host, port)) as conn:
                conn.sendall(b"U")
                conn.recv(1)
                udp, data = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), os.urandom(size)
                count, begun = int(mbit * 1e6 / 8 / size * 4), time.monotonic()
                for at in range(count):
                    if at % 10 == 0:
                        time.sleep(max(0, begun + at * size * 8 / mbit / 1e6 - time.monotonic()))
                    udp.sendto(data, (host, port + 1))
                took = time.monotonic() - begun
                print(f"UDP {size} байт, {count * size * 8 / took / 1e6:.0f} Мбит/с: не дошло {100 - json.loads(conn.makefile().read()) * 100 / count:.1f} % из {count}", flush=True)
    for segment in (0, 900):
        conn = socket.socket()
        if segment:
            conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_MAXSEG, segment)
        conn.connect((host, port))
        conn.sendall(b"T")
        data, end = os.urandom(65536), time.monotonic() + 6
        while time.monotonic() < end:
            conn.sendall(data)
        info = conn.getsockopt(socket.IPPROTO_TCP, 11, 232)  # struct tcp_info ядра Linux
        again, sent = struct.unpack_from("I", info, 100)[0], struct.unpack_from("I", info, 136)[0]
        conn.shutdown(socket.SHUT_WR)
        total, took = json.loads(conn.makefile().read())
        print(f"TCP, сегмент {segment or 'обычный'}: {total * 8 / took / 1e6:.1f} Мбит/с, повторено {again} из {sent}", flush=True)
        conn.close()


{"take": lambda: take(int(sys.argv[2])), "send": lambda: send(sys.argv[2], int(sys.argv[3]))}[sys.argv[1]]()
