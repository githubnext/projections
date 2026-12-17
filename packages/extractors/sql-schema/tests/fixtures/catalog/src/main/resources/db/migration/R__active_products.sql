CREATE OR REPLACE VIEW `active_products` AS SELECT `id`, `title` FROM `products` WHERE `stock` > 0;
