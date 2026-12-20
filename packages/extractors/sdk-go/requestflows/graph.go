package requestflows

// The extraction a composition builds: entities and relationships, each kept once by ID.

import (
	"bytes"
	"encoding/json"
	"fmt"
	"sort"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// Graph accumulates an extraction's items, deduplicated by ID: the first entity or relationship with an ID is kept, so
// stages that draw the same item agree on it without coordinating. Draw and Connect add items with typed data; Entity
// and Relate, with data as a map and no namespace check, are the escape hatch.
type Graph struct {
	entities      map[string]*extractor.Entity
	relationships map[string]*extractor.Relationship
}

// NewGraph is an empty graph.
func NewGraph() *Graph {
	return &Graph{entities: map[string]*extractor.Entity{}, relationships: map[string]*extractor.Relationship{}}
}

// Entity adds e, unless an entity with its ID is already drawn, and returns the one drawn.
func (g *Graph) Entity(e *extractor.Entity) *extractor.Entity {
	if found, ok := g.entities[e.ID]; ok {
		return found
	}
	g.entities[e.ID] = e
	return e
}

// Lookup is the entity drawn with id, or nil.
func (g *Graph) Lookup(id string) *extractor.Entity { return g.entities[id] }

// Relate draws a relationship of kind from one entity to another, with ID `kind:from->to`, unless it is already drawn.
func (g *Graph) Relate(kind, from, to string, data map[string]any) {
	id := RelationshipID(kind, from, to)
	if _, ok := g.relationships[id]; !ok {
		g.relationships[id] = &extractor.Relationship{ID: id, Kind: kind, From: from, To: to, Data: data}
	}
}

// RelationshipID is the ID Relate gives a relationship.
func RelationshipID(kind, from, to string) string { return kind + ":" + from + "->" + to }

// Entities are the drawn entities, sorted by ID.
func (g *Graph) Entities() []*extractor.Entity {
	out := make([]*extractor.Entity, 0, len(g.entities))
	for _, e := range g.entities {
		out = append(out, e)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out
}

// Relationships are the drawn relationships, sorted by ID.
func (g *Graph) Relationships() []*extractor.Relationship {
	out := make([]*extractor.Relationship, 0, len(g.relationships))
	for _, r := range g.relationships {
		out = append(out, r)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out
}

// Replace swaps the graph's items for entities and relationships (as a stage that redraws it, such as Detail, does).
func (g *Graph) Replace(entities []*extractor.Entity, relationships []*extractor.Relationship) {
	g.entities, g.relationships = map[string]*extractor.Entity{}, map[string]*extractor.Relationship{}
	for _, e := range entities {
		g.entities[e.ID] = e
	}
	for _, r := range relationships {
		g.relationships[r.ID] = r
	}
}

// Node is an entity a stage draws with typed data: a struct (or a map, as an escape hatch) that encodes to a JSON
// object, serialized as encoding/json would (fields by their json tags, in declaration order; map keys sorted).
type Node[T any] struct {
	ID, Kind, Label string
	Data            T
	Evidence        []extractor.Evidence
}

// Edge is a relationship a stage draws with typed data (see Node). Its ID is RelationshipID(Kind, From, To).
type Edge[T any] struct {
	Kind, From, To string
	Data           T
}

// NoData is the data of an item that carries none.
type NoData struct{}

// Draw adds node to g unless an entity with its ID is drawn already, as Graph.Entity does. Its ID is in a namespace of
// the convention's own, `<namespace>:<key>` (Namespace.ID), never one of the built-in's (Reserved): a stage can't
// replace the built-in's items.
func Draw[T any](g *Graph, node Node[T]) error {
	namespace, key, ok := strings.Cut(node.ID, ":")
	if !ok || key == "" {
		return fmt.Errorf("entity %q has no namespace: give it an ID in one of the convention's own, as Namespace(\"service\").ID(\"store\")", node.ID)
	}
	if err := Namespace(namespace).Check(); err != nil {
		return fmt.Errorf("entity %s: %w", node.ID, err)
	}
	return draw(g, node)
}

// draw adds node to g, in any namespace: the built-in's own stages draw with it.
func draw[T any](g *Graph, node Node[T]) error {
	data, err := dataOf(node.Data)
	if err != nil {
		return fmt.Errorf("%s: %w", node.ID, err)
	}
	g.Entity(&extractor.Entity{ID: node.ID, Kind: node.Kind, Label: node.Label, Data: data, Evidence: node.Evidence})
	return nil
}

// Connect adds edge to g unless a relationship with its ID is drawn already, as Graph.Relate does.
func Connect[T any](g *Graph, edge Edge[T]) error {
	data, err := dataOf(edge.Data)
	if err != nil {
		return fmt.Errorf("%s: %w", RelationshipID(edge.Kind, edge.From, edge.To), err)
	}
	g.Relate(edge.Kind, edge.From, edge.To, data)
	return nil
}

// dataOf is value as an item's data: a JSON object, nil when empty. A map[string]any passes through unchanged.
func dataOf(value any) (map[string]any, error) {
	if value == nil {
		return nil, nil
	}
	if data, ok := value.(map[string]any); ok {
		return data, nil
	}
	text, err := json.Marshal(value)
	if err != nil {
		return nil, err
	}
	// A nil pointer, map or interface is no data.
	if string(text) == "null" {
		return nil, nil
	}
	if text[0] != '{' {
		return nil, fmt.Errorf("data must encode to a JSON object, not %s", text)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.UseNumber()
	var data map[string]any
	if err := decoder.Decode(&data); err != nil {
		return nil, err
	}
	if len(data) == 0 {
		return nil, nil
	}
	return data, nil
}
