// Command nxt-conformance plays the conformance suite through the Go binding.
//
//	nxt-conformance [-features detect,replay] [folder]
//
// Exit status 0 when every case that ran passed, 1 at a mismatch, 2 on a bad file.
package main

import (
	"errors"
	"flag"
	"fmt"
	"os"
	"sort"
	"strings"

	nxaitick "github.com/rajabitr/nxaiTick/bindings/go"
)

func main() {
	features := flag.String("features", strings.Join(nxaitick.DefaultFeatures, ","), "features the native core was built with")
	flag.Parse()
	folder := flag.Arg(0)
	if folder == "" {
		var err error
		if folder, err = nxaitick.FindSuite(); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(2)
		}
	}
	var have []string
	for _, f := range strings.Split(*features, ",") {
		if f != "" {
			have = append(have, f)
		}
	}
	report, err := nxaitick.RunSuite(folder, have)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		if errors.Is(err, nxaitick.ErrMismatch) {
			os.Exit(1)
		}
		os.Exit(2)
	}
	var names []string
	for name := range report.Skipped {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		fmt.Printf("skipped %s: needs %s\n", name, strings.Join(report.Skipped[name], ", "))
	}
	fmt.Printf("%d cases passed, %d skipped\n", len(report.Passed), len(report.Skipped))
}
