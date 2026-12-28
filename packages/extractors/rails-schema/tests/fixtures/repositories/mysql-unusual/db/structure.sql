-- MariaDB dump 10.19  Distrib 10.11.6-MariaDB, for debian-linux-gnu (x86_64)
--
-- Host: localhost    Database: legacy
-- ------------------------------------------------------
# A hash comment, which MySQL reads as a comment too
/*!40101 SET NAMES utf8mb4 */;
CREATE DATABASE /*!32312 IF NOT EXISTS*/ `legacy` /*!40100 DEFAULT CHARACTER SET utf8mb4 */;
USE `legacy`;
LOCK TABLES `widgets` WRITE;
UNLOCK TABLES;
CREATE TABLE IF NOT EXISTS `widgets` (
  `id` int(11) unsigned zerofill NOT NULL AUTO_INCREMENT,
  `code` varchar(40) NOT NULL DEFAULT '',
  `uuid` uuid DEFAULT NULL,
  `data` longtext CHARACTER SET utf8mb4 COLLATE utf8mb4_bin DEFAULT NULL CHECK (json_valid(`data`)),
  `price` decimal(8,3) unsigned DEFAULT 0.000,
  `weight` double(8,2) DEFAULT NULL,
  `hidden` int DEFAULT NULL INVISIBLE,
  `kind` enum('a','b''s') CHARACTER SET latin1 DEFAULT 'a',
  `made_at` datetime DEFAULT current_timestamp(),
  `note` varchar(10) DEFAULT 'it''s \'quoted\'',
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `index_widgets_on_code` (`code`) COMMENT 'one per code',
  KEY `index_widgets_on_made_at` USING BTREE (`made_at`)
) ENGINE=Aria DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci PAGE_CHECKSUM=1
/*!50100 PARTITION BY RANGE (`id`)
(PARTITION `p0` VALUES LESS THAN (1000) ENGINE = Aria,
 PARTITION `p1` VALUES LESS THAN MAXVALUE ENGINE = Aria) */;
CREATE TABLE `parts` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `widget_id` int(11) unsigned zerofill DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `widget_id` (`widget_id`),
  CONSTRAINT `parts_ibfk_1` FOREIGN KEY (`widget_id`) REFERENCES `widgets` (`id`) ON DELETE NO ACTION ON UPDATE SET DEFAULT
) ENGINE=InnoDB;
ALTER TABLE `parts` ADD CONSTRAINT `parts_self_fk` FOREIGN KEY (`id`) REFERENCES `parts` (`id`);
ALTER TABLE `parts` ADD COLUMN `extra` int;
ALTER TABLE `parts` ALTER COLUMN `widget_id` SET DEFAULT 1;
CREATE INDEX `index_parts_on_widget_id_and_id` ON `parts` (`widget_id`, `id`);
CREATE TABLE `odd` (`id` int PRIMARY KEY);
INSERT INTO `schema_migrations` (version) VALUES ('1'),('20200101000000'),('20191231000000');
INSERT INTO `schema_migrations` (version) VALUES (20210101000000);
