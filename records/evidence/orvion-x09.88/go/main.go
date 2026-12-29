// Вторая реализация для orvion-x09.88: crypto/mldsa стандартной библиотеки Go.
// Задания и ответы те же, что у rust/src/main.rs.
package main

import (
	"bufio"
	"crypto/mldsa"
	"encoding/hex"
	"fmt"
	"os"
	"strings"
)

func field(text string) []byte {
	if text == "-" {
		return nil
	}
	data, err := hex.DecodeString(text)
	if err != nil {
		panic(err)
	}
	return data
}

func answer(line string) string {
	words := strings.Split(line, " ")
	switch words[0] {
	case "key", "sign":
		key, err := mldsa.NewPrivateKey(mldsa.MLDSA65(), field(words[1]))
		if err != nil {
			return "отказ"
		}
		if words[0] == "key" {
			return hex.EncodeToString(key.PublicKey().Bytes())
		}
		signature, err := key.Sign(nil, field(words[3]), &mldsa.Options{Context: string(field(words[2]))})
		if err != nil {
			return "отказ"
		}
		return hex.EncodeToString(signature)
	case "verify":
		key, err := mldsa.NewPublicKey(mldsa.MLDSA65(), field(words[1]))
		if err != nil {
			return "неверно"
		}
		options := &mldsa.Options{Context: string(field(words[2]))}
		if mldsa.Verify(key, field(words[3]), field(words[4]), options) != nil {
			return "неверно"
		}
		return "верно"
	}
	panic("неизвестное задание")
}

func main() {
	in := bufio.NewScanner(os.Stdin)
	in.Buffer(nil, 1<<24)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for in.Scan() {
		fmt.Fprintln(out, answer(in.Text()))
	}
	if in.Err() != nil {
		panic(in.Err())
	}
}
