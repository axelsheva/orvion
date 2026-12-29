// Вторая реализация для orvion-x09.11: стандартная библиотека Go. Задания те же, что у stand/src/bin/samples.rs.
// Закрытый ключ ML-KEM-768 здесь — затравка d и z, 64 байта.
package main

import (
	"bufio"
	"crypto/aes"
	"crypto/cipher"
	"crypto/ecdh"
	"crypto/mlkem"
	"crypto/mlkem/mlkemtest"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"strings"
)

func text(parts ...[]byte) string {
	words := make([]string, len(parts))
	for i, part := range parts {
		words[i] = hex.EncodeToString(part)
		if words[i] == "" {
			words[i] = "-"
		}
	}
	return strings.Join(words, " ")
}

func aead(key, iv []byte) (cipher.AEAD, error) {
	if len(iv) != 12 {
		return nil, errors.New("nonce")
	}
	block, err := aes.NewCipher(key)
	if err != nil {
		return nil, err
	}
	return cipher.NewGCM(block)
}

func answer(task string, f [][]byte) (string, error) {
	switch task {
	case "generate":
		key, err := mlkem.GenerateKey768()
		if err != nil {
			return "", err
		}
		return text(key.Bytes(), key.EncapsulationKey().Bytes()), nil
	case "public":
		key, err := mlkem.NewDecapsulationKey768(f[0])
		if err != nil {
			return "", err
		}
		return text(key.EncapsulationKey().Bytes()), nil
	case "encapsulate":
		key, err := mlkem.NewEncapsulationKey768(f[0])
		if err != nil {
			return "", err
		}
		if len(f) > 1 { // случайность m задана образцом
			secret, ciphertext, err := mlkemtest.Encapsulate768(key, f[1])
			return text(ciphertext, secret), err
		}
		secret, ciphertext := key.Encapsulate()
		return text(ciphertext, secret), nil
	case "decapsulate":
		key, err := mlkem.NewDecapsulationKey768(f[0])
		if err != nil {
			return "", err
		}
		secret, err := key.Decapsulate(f[1])
		return text(secret), err
	case "x25519":
		key, err := ecdh.X25519().NewPrivateKey(f[0])
		if err != nil {
			return "", err
		}
		peer, err := ecdh.X25519().NewPublicKey(f[1])
		if err != nil {
			return "", err
		}
		secret, err := key.ECDH(peer)
		return text(secret), err
	case "seal", "open":
		gcm, err := aead(f[0], f[1])
		if err != nil {
			return "", err
		}
		if task == "seal" {
			return text(gcm.Seal(nil, f[1], f[3], f[2])), nil
		}
		plain, err := gcm.Open(nil, f[1], f[3], f[2])
		return text(plain), err
	case "sha256":
		sum := sha256.Sum256(f[0])
		return text(sum[:]), nil
	}
	panic("неизвестное задание")
}

func main() {
	in := bufio.NewScanner(os.Stdin)
	in.Buffer(nil, 1<<24)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for in.Scan() {
		words := strings.Split(in.Text(), " ")
		fields := make([][]byte, len(words)-1)
		for i, word := range words[1:] {
			if word != "-" {
				data, err := hex.DecodeString(word)
				if err != nil {
					panic(err)
				}
				fields[i] = data
			}
		}
		result, err := answer(words[0], fields)
		if err != nil {
			result = "отказ"
		}
		fmt.Fprintln(out, result)
	}
	if in.Err() != nil {
		panic(in.Err())
	}
}
