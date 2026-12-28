package main

import (
	"context"
	"errors"
	"io"
	"net"
	"strings"
	"sync"
	"time"
)

type packets struct {
	net.PacketConn
	lock sync.Mutex
	peer net.Addr
}

type accepted struct {
	ID   uint64 `json:"id"`
	From string `json:"from"`
}

var (
	streamLock sync.RWMutex
	streams    = map[uint64]io.Closer{}
	lastID     uint64
	errUnknown = errors.New("unknown connection")
)

func keep(c io.Closer) uint64 {
	streamLock.Lock()
	defer streamLock.Unlock()
	lastID++
	streams[lastID] = c
	return lastID
}

func find(id uint64) io.Closer {
	streamLock.RLock()
	defer streamLock.RUnlock()
	return streams[id]
}

func dial(network, address string) (uint64, error) {
	c, err := current()
	if err != nil {
		return 0, err
	}
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	conn, err := c.Dial(ctx, network, address)
	if err != nil {
		return 0, err
	}
	return keep(conn), nil
}

func listen(network, address string) (uint64, error) {
	c, err := current()
	if err != nil {
		return 0, err
	}
	if strings.HasPrefix(network, "udp") {
		conn, err := c.ListenUDP(address)
		if err != nil {
			return 0, err
		}
		return keep(&packets{PacketConn: conn}), nil
	}
	listener, err := c.ListenTCP(address)
	if err != nil {
		return 0, err
	}
	return keep(listener), nil
}

func accept(id uint64) (*accepted, error) {
	listener, ok := find(id).(net.Listener)
	if !ok {
		return nil, errUnknown
	}
	conn, err := listener.Accept()
	if err != nil {
		return nil, err
	}
	return &accepted{ID: keep(conn), From: conn.RemoteAddr().String()}, nil
}

func (p *packets) Read(data []byte) (int, error) {
	n, from, err := p.ReadFrom(data)
	if err == nil {
		p.lock.Lock()
		p.peer = from
		p.lock.Unlock()
	}
	return n, err
}

func (p *packets) Write(data []byte) (int, error) {
	p.lock.Lock()
	peer := p.peer
	p.lock.Unlock()
	if peer == nil {
		return 0, errUnknown
	}
	return p.WriteTo(data, peer)
}

func read(id uint64, data []byte) int {
	r, ok := find(id).(io.Reader)
	if !ok {
		return -1
	}
	n, err := r.Read(data)
	if n > 0 || err == nil {
		return n
	}
	if errors.Is(err, io.EOF) {
		return 0
	}
	return -1
}

func write(id uint64, data []byte) int {
	w, ok := find(id).(io.Writer)
	if !ok {
		return -1
	}
	n, err := w.Write(data)
	if err != nil {
		return -1
	}
	return n
}

func closeStream(id uint64) {
	streamLock.Lock()
	c := streams[id]
	delete(streams, id)
	streamLock.Unlock()
	if c != nil {
		_ = c.Close()
	}
}

func closeAll() {
	streamLock.Lock()
	open := streams
	streams = map[uint64]io.Closer{}
	streamLock.Unlock()
	for _, c := range open {
		_ = c.Close()
	}
}
