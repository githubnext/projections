package requestflows

// The extraction a composition builds: entities and relationships, each kept once by ID.

import (
	"sort"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// Graph accumulates an extraction's items, deduplicated by ID: the first entity or relationship with an ID is kept, so
// passes that draw the same item agree on it without coordinating.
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

// Replace swaps the graph's items for entities and relationships (as a pass that redraws it, such as Detail, does).
func (g *Graph) Replace(entities []*extractor.Entity, relationships []*extractor.Relationship) {
	g.entities, g.relationships = map[string]*extractor.Entity{}, map[string]*extractor.Relationship{}
	for _, e := range entities {
		g.entities[e.ID] = e
	}
	for _, r := range relationships {
		g.relationships[r.ID] = r
	}
}
