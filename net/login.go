package main

import (
	"context"
	"errors"
	"net/url"
	"strings"
	"sync"
	"time"

	mgm "github.com/netbirdio/netbird/shared/management/client"
	"golang.org/x/oauth2"
	"golang.zx2c4.com/wireguard/wgctrl/wgtypes"
)

type loginInfo struct {
	Link string `json:"link"`
	Code string `json:"code"`
}

type pendingLogin struct {
	config  oauth2.Config
	device  *oauth2.DeviceAuthResponse
	idToken bool
}

var (
	loginLock sync.Mutex
	pending   *pendingLogin
)

func beginLogin(server string) (*loginInfo, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	address, tls, err := parseServer(server)
	if err != nil {
		return nil, err
	}
	key, err := wgtypes.GeneratePrivateKey()
	if err != nil {
		return nil, err
	}
	client, err := mgm.NewClient(ctx, address, key, tls)
	if err != nil {
		return nil, err
	}
	defer client.Close()
	flow, err := client.GetDeviceAuthorizationFlow()
	if err != nil {
		return nil, err
	}
	provider := flow.GetProviderConfig()
	next := &pendingLogin{idToken: provider.GetUseIDToken()}
	next.config = oauth2.Config{
		ClientID: provider.GetClientID(),
		Scopes:   strings.Fields(provider.GetScope()),
		Endpoint: oauth2.Endpoint{
			DeviceAuthURL: provider.GetDeviceAuthEndpoint(),
			TokenURL:      provider.GetTokenEndpoint(),
			AuthStyle:     oauth2.AuthStyleInParams,
		},
	}
	var extra []oauth2.AuthCodeOption
	if provider.GetAudience() != "" {
		extra = append(extra, oauth2.SetAuthURLParam("audience", provider.GetAudience()))
	}
	next.device, err = next.config.DeviceAuth(ctx, extra...)
	if err != nil {
		return nil, err
	}
	loginLock.Lock()
	pending = next
	loginLock.Unlock()
	link := next.device.VerificationURIComplete
	if link == "" {
		link = next.device.VerificationURI
	}
	return &loginInfo{Link: link, Code: next.device.UserCode}, nil
}

func waitLogin() (string, error) {
	loginLock.Lock()
	current := pending
	loginLock.Unlock()
	if current == nil {
		return "", errors.New("no sign-in is waiting")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Minute)
	defer cancel()
	token, err := current.config.DeviceAccessToken(ctx, current.device)
	if err != nil {
		return "", err
	}
	if !current.idToken {
		return token.AccessToken, nil
	}
	id, ok := token.Extra("id_token").(string)
	if !ok {
		return "", errors.New("the server sent no identity token")
	}
	return id, nil
}

func parseServer(server string) (string, bool, error) {
	if !strings.Contains(server, "://") {
		server = "https://" + server
	}
	parsed, err := url.Parse(server)
	if err != nil {
		return "", false, err
	}
	if parsed.Hostname() == "" {
		return "", false, errors.New("the server address is empty")
	}
	tls := parsed.Scheme == "https"
	host := parsed.Host
	if parsed.Port() == "" && tls {
		host += ":443"
	} else if parsed.Port() == "" {
		host += ":80"
	}
	return host, tls, nil
}
