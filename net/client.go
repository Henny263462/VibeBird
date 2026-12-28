package main

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"os"
	"strings"
	"sync"
	"time"

	"github.com/netbirdio/netbird/client/embed"
)

type startOptions struct {
	Server   string `json:"server"`
	Name     string `json:"name"`
	Token    string `json:"token"`
	SetupKey string `json:"setup_key"`
	Config   string `json:"config"`
	State    string `json:"state"`
}

type device struct {
	Name    string  `json:"name"`
	Address string  `json:"address"`
	Online  bool    `json:"online"`
	Linked  bool    `json:"linked"`
	Relayed bool    `json:"relayed"`
	Latency float64 `json:"latency_ms"`
}

type overview struct {
	Name    string   `json:"name"`
	Address string   `json:"address"`
	Devices []device `json:"devices"`
}

var (
	clientLock sync.RWMutex
	client     *embed.Client
	errOffline = errors.New("not connected to NetBird")
)

func start(o startOptions) error {
	clientLock.Lock()
	defer clientLock.Unlock()
	if client != nil {
		return nil
	}
	port, mtu := 0, uint16(1400)
	next, err := embed.New(embed.Options{
		DeviceName:    o.Name,
		ManagementURL: o.Server,
		JWTToken:      o.Token,
		SetupKey:      o.SetupKey,
		PrivateKey:    savedKey(o),
		ConfigPath:    o.Config,
		StatePath:     o.State,
		WireguardPort: &port,
		MTU:           &mtu,
		LogOutput:     io.Discard,
	})
	if err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	if err := next.Start(ctx); err != nil {
		return err
	}
	client = next
	return nil
}

func savedKey(o startOptions) string {
	if o.Token != "" || o.SetupKey != "" {
		return ""
	}
	raw, err := os.ReadFile(o.Config)
	if err != nil {
		return ""
	}
	var saved struct{ PrivateKey string }
	if json.Unmarshal(raw, &saved) != nil {
		return ""
	}
	return saved.PrivateKey
}

func stop() error {
	clientLock.Lock()
	defer clientLock.Unlock()
	if client == nil {
		return nil
	}
	closeAll()
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	err := client.Stop(ctx)
	client = nil
	return err
}

func current() (*embed.Client, error) {
	clientLock.RLock()
	defer clientLock.RUnlock()
	if client == nil {
		return nil, errOffline
	}
	return client, nil
}

func status() (*overview, error) {
	c, err := current()
	if err != nil {
		return nil, err
	}
	full, err := c.Status()
	if err != nil {
		return nil, err
	}
	offline := map[string]bool{}
	if sync, err := c.GetLatestSyncResponse(); err == nil {
		for _, p := range sync.GetNetworkMap().GetOfflinePeers() {
			offline[p.GetWgPubKey()] = true
		}
	}
	result := &overview{Name: shortName(full.LocalPeerState.FQDN), Address: plainAddress(full.LocalPeerState.IP), Devices: []device{}}
	for _, p := range full.Peers {
		result.Devices = append(result.Devices, device{
			Name:    shortName(p.FQDN),
			Address: plainAddress(p.IP),
			Online:  !offline[p.PubKey],
			Linked:  p.ConnStatus.String() == "Connected",
			Relayed: p.Relayed,
			Latency: float64(p.Latency.Microseconds()) / 1000,
		})
	}
	return result, nil
}

func shortName(name string) string {
	short, _, _ := strings.Cut(name, ".")
	return short
}

func plainAddress(address string) string {
	plain, _, _ := strings.Cut(address, "/")
	return plain
}
