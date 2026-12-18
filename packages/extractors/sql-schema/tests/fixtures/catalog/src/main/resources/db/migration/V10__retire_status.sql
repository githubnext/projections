ALTER TABLE `products` DROP COLUMN `status`;
RENAME TABLE `categories` TO `product_categories`;
INSERT INTO `product_categories` (`name`) VALUES ('Uncategorized');
