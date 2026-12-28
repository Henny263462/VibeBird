package main

/*
#include <stdint.h>
#include <stdlib.h>
*/
import "C"

import (
	"encoding/json"
	"io"
	"unsafe"

	"github.com/sirupsen/logrus"
)

func init() {
	logrus.SetOutput(io.Discard)
}

func main() {}

type reply struct {
	Error string `json:"error,omitempty"`
	Value any    `json:"value,omitempty"`
}

func answer(value any, err error) *C.char {
	r := reply{Value: value}
	if err != nil {
		r = reply{Error: err.Error()}
	}
	raw, err := json.Marshal(r)
	if err != nil {
		raw = []byte(`{"error":"encoding failed"}`)
	}
	return C.CString(string(raw))
}

//export vb_free
func vb_free(text *C.char) {
	C.free(unsafe.Pointer(text))
}

//export vb_login_begin
func vb_login_begin(server *C.char) *C.char {
	value, err := beginLogin(C.GoString(server))
	return answer(value, err)
}

//export vb_login_wait
func vb_login_wait() *C.char {
	token, err := waitLogin()
	return answer(token, err)
}

//export vb_start
func vb_start(options *C.char) *C.char {
	var o startOptions
	if err := json.Unmarshal([]byte(C.GoString(options)), &o); err != nil {
		return answer(nil, err)
	}
	return answer(nil, start(o))
}

//export vb_stop
func vb_stop() *C.char {
	return answer(nil, stop())
}

//export vb_status
func vb_status() *C.char {
	value, err := status()
	return answer(value, err)
}

//export vb_dial
func vb_dial(network, address *C.char) *C.char {
	id, err := dial(C.GoString(network), C.GoString(address))
	return answer(id, err)
}

//export vb_listen
func vb_listen(network, address *C.char) *C.char {
	id, err := listen(C.GoString(network), C.GoString(address))
	return answer(id, err)
}

//export vb_accept
func vb_accept(id C.uint64_t) *C.char {
	value, err := accept(uint64(id))
	return answer(value, err)
}

//export vb_read
func vb_read(id C.uint64_t, data *C.uint8_t, size C.uint32_t) C.int64_t {
	return C.int64_t(read(uint64(id), unsafe.Slice((*byte)(data), int(size))))
}

//export vb_write
func vb_write(id C.uint64_t, data *C.uint8_t, size C.uint32_t) C.int64_t {
	return C.int64_t(write(uint64(id), unsafe.Slice((*byte)(data), int(size))))
}

//export vb_close
func vb_close(id C.uint64_t) {
	closeStream(uint64(id))
}
