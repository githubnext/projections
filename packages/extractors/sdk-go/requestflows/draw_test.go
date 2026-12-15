package requestflows

import (
	"reflect"
	"testing"
)

func routeEntry(method, path string) *Entry {
	r := &route{method: method, path: path}
	return &Entry{ID: routeID(r), Kind: "route", Label: method + " " + path, route: r}
}

func TestALoneRouteIsGroupedUnderItsPrefix(t *testing.T) {
	g := NewGraph()
	groupRoutes(g, []*Entry{routeEntry("POST", "/api/orders"), routeEntry("GET", "/healthz")})
	for prefix, member := range map[string]string{"/api/orders": "route:POST /api/orders", "/healthz": "route:GET /healthz"} {
		group := g.Lookup("routes:" + prefix)
		if group == nil || group.Kind != "module" || group.Label != prefix {
			t.Fatalf("group for %s: %+v", prefix, group)
		}
		if _, ok := g.relationships[RelationshipID("contains", group.ID, member)]; !ok {
			t.Errorf("%s doesn't contain %s", group.ID, member)
		}
	}
}

// A second route under a prefix joins the group the first already had: the group itself is the same on both sides, so
// a comparison adds only the new route and its containment.
func TestASecondRouteLeavesItsGroupUnchanged(t *testing.T) {
	before, after := NewGraph(), NewGraph()
	groupRoutes(before, []*Entry{routeEntry("POST", "/api/orders")})
	groupRoutes(after, []*Entry{routeEntry("POST", "/api/orders"), routeEntry("GET", "/api/orders/{id}")})
	if !reflect.DeepEqual(before.Entities(), after.Entities()) {
		t.Errorf("the group changed:\nbefore %+v\nafter  %+v", before.Entities()[0], after.Entities()[0])
	}
	kept := RelationshipID("contains", "routes:/api/orders", "route:POST /api/orders")
	if !reflect.DeepEqual(before.relationships[kept], after.relationships[kept]) {
		t.Errorf("the first route's containment changed")
	}
	if len(after.relationships) != 2 {
		t.Errorf("after: %d relationships, want the group's two", len(after.relationships))
	}
}
