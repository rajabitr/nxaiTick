package main

import (
	"fmt"
	nxaitick "github.com/rajabitr/nxaiTick/bindings/go"
)

func main() {
	chart, _ := nxaitick.NewEngine()
	defer chart.Close()
	bars := []nxaitick.Bar{{Time: 1767225600000, Open: 100, High: 110.5, Low: 99.5, Close: 105.25, Volume: 1200}, {Time: 1767225660000, Open: 105.25, High: 106, Low: 104, Close: 104.5, Volume: 800}}
	chart.Send(new(nxaitick.Commands).Resize(800, 400, 1).SetBars(bars, 60_000, 2))
	frame, _ := chart.Frame(nil) // renders, answers MeasureText, renders again
	fmt.Println(len(frame.Display), "bytes in", frame.Renders, "renders")
}
