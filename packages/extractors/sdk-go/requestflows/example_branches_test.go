package requestflows_test

import (
	"fmt"
	"go/types"

	"github.com/githubnext/projections/packages/extractors/sdk-go/requestflows"
)

// A dispatcher hands the rest of the path on: the call records which of its parameters each argument becomes, and the
// branch it is made in.
func ExampleFacts_CallsIn() {
	analysis, err := requestflows.Analyze(paths, []string{"./..."})
	if err != nil {
		fmt.Println(err)
		return
	}
	serve, err := analysis.Function("api.(*Handler).ServeHTTP")
	if err != nil {
		fmt.Println(err)
		return
	}
	facts := analysis.Facts()
	for _, call := range facts.CallsIn(serve) {
		for _, argument := range call.Arguments {
			if argument.Slice {
				fmt.Println(call.Callee.Name(), argument.Param.Name(), "=", argument.Value.Text, "from", argument.Low)
				fmt.Println("when", facts.Branches[call.Branch].Conditions[2].Text)
			}
		}
	}
	// Output:
	// orders path = path from 2
	// when path[2] == "orders"
}

// A path dispatcher's routes: the orders dispatcher, handed the rest of the path under either head, serves its routes
// under each; each route runs what its branch calls.
func ExampleAnalysis_PathRoutes() {
	analysis, err := requestflows.Analyze(paths, []string{"./..."})
	if err != nil {
		fmt.Println(err)
		return
	}
	routes, err := analysis.PathRoutes(requestflows.PathDispatch{Func: "api.(*Handler).ServeHTTP", Variable: "path", Prefix: "/shop/"})
	if err != nil {
		fmt.Println(err)
		return
	}
	for _, route := range routes {
		fmt.Println(route.Pattern, route.Runs(nil)[0].Name())
	}
	// Output:
	// /shop/malls/{}/orders/all/… list
	// /shop/malls/{}/orders/list/… list
	// /shop/malls/{}/orders/refund refund
	// /shop/malls/{}/orders/{}/{}/{}/… missing
	// /shop/stores/{} store
	// /shop/stores/{}/orders/all/… list
	// /shop/stores/{}/orders/list/… list
	// /shop/stores/{}/orders/refund refund
	// /shop/stores/{}/orders/{}/{}/{}/… missing
}

// An entry point for each method of one handler, each reaching only what the handler does for its method: the GET
// skips the write the handler makes after its GET branch returns.
func ExampleFacts_ForMethod() {
	const methods requestflows.Namespace = "method"
	methodOf := map[string]string{}
	var facts *requestflows.Facts
	entries := requestflows.Pass{Name: "methods", Run: func(flow *requestflows.Flow) error {
		store, err := flow.Function("api.(*Handler).store")
		if err != nil {
			return err
		}
		facts = flow.Facts()
		for _, method := range []string{"GET", "PUT"} {
			entry, err := flow.AddEntry(methods, method, method+" store", nil)
			if err != nil {
				return err
			}
			entry.Runs(store)
			methodOf[entry.ID] = method
		}
		return nil
	}}
	stores := func(_, callee *types.Func) (requestflows.Verdict, requestflows.Boundary) {
		if callee.Name() == "write" {
			return requestflows.Cross, requestflows.Boundary{System: "Store", Write: true}
		}
		return requestflows.Follow, requestflows.Boundary{}
	}
	classifyFor := func(entry *requestflows.Entry) requestflows.Classify {
		return facts.ForMethod(methodOf[entry.ID]).Classify(stores)
	}
	passes := requestflows.Default(requestflows.Options{}).
		Before(requestflows.PassReach, entries).
		After(requestflows.PassReach, requestflows.BoundaryReachFor(classifyFor))
	printItemsIn(paths, passes, "reaches:method")
	// Output:
	// reaches:method:PUT->boundary:store:write
}
