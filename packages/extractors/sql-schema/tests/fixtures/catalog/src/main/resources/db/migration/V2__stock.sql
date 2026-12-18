ALTER TABLE `products` ADD COLUMN `stock` int NOT NULL DEFAULT 0 AFTER `price`;
ALTER TABLE `products` MODIFY `title` varchar(255) NOT NULL;
ALTER TABLE `products` CHANGE `sku` `code` varchar(40) NOT NULL;
CREATE INDEX `idx_products_code` ON `products` (`code`);
