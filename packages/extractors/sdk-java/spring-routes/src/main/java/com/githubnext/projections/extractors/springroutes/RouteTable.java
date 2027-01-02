package com.githubnext.projections.extractors.springroutes;

import com.githubnext.projections.extractor.schema.Extraction;
import java.util.List;

/**
 * What the stages of a composition share. A stage may change either part.
 *
 * @param routes the application's routes, in order of path. After {@link SpringRoutes#STAGE_SELECT} they are the ones
 *     to draw
 * @param extraction what the stages have drawn so far. {@link SpringRoutes#STAGE_ROUTES} adds an entity for each route,
 *     in their order
 */
public record RouteTable(List<Route> routes, Extraction extraction) {}
