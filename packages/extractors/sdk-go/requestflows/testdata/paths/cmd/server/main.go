package main

import (
	"log"
	"net/http"

	"example.com/paths/api"
)

func main() {
	http.Handle("/shop/", &api.Handler{})
	log.Fatal(http.ListenAndServe(":8080", nil))
}
