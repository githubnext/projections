-- MySQL dump 10.13
/*!40101 SET NAMES utf8mb4 */;
# hash comment
DROP TABLE IF EXISTS `everything`;
CREATE TABLE `everything` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `i` int NOT NULL DEFAULT '0',
  `i2` int(11) unsigned zerofill DEFAULT NULL,
  `mi` mediumint DEFAULT '-3',
  `si` smallint DEFAULT '7',
  `ti` tinyint(1) NOT NULL DEFAULT '0',
  `ti2` tinyint(1) unsigned DEFAULT '1',
  `ti3` tinyint DEFAULT '2',
  `bo` boolean DEFAULT TRUE,
  `vc` varchar(191) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL COMMENT 'a ''quoted'' comment',
  `nvc` nvarchar(10),
  `c` char(36) NOT NULL,
  `t` text,
  `tt` tinytext,
  `mt` mediumtext,
  `lt` longtext,
  `ts` timestamp NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
  `ts2` timestamp(6) NULL DEFAULT NULL,
  `dt` datetime(3) DEFAULT NULL,
  `tm` time DEFAULT NULL,
  `d` date DEFAULT '2024-01-01',
  `y` year DEFAULT NULL,
  `dec` decimal(10,2) NOT NULL DEFAULT '0.00',
  `dbl` double DEFAULT '1.5',
  `dbl2` double(8,2) DEFAULT NULL,
  `fl` float DEFAULT '3',
  `fl2` float(10,3) DEFAULT '2.5e3',
  `e` enum('a','b''c','d\'e') DEFAULT 'a',
  `s` set('x','y') DEFAULT NULL,
  `j` json DEFAULT NULL,
  `bin` binary(16) DEFAULT NULL,
  `vb` varbinary(255),
  `bl` blob,
  `lb` longblob,
  `mb` mediumblob,
  `tb` tinyblob,
  `g` geometry NOT NULL /*!80003 SRID 4326 */,
  `pt` point,
  `pg` polygon,
  `ls` linestring,
  `gen` int GENERATED ALWAYS AS ((`i` + 1)) VIRTUAL,
  `weird type` mystery(1, 'a', b) DEFAULT x'00',
  `bit` bit(1) DEFAULT b'1',
  `neg` int DEFAULT -1,
  `expr` varchar(10) DEFAULT (uuid()),
  `neste` int DEFAULT ((1 + (2))),
  `ч` int DEFAULT '٣',
  `Ünï` varchar(5) DEFAULT 'é',
  PRIMARY KEY (`id`),
  UNIQUE KEY `everything_c_unique` (`c`),
  UNIQUE `bare_unique` (`i`),
  KEY `everything_i_index` (`i`) USING BTREE,
  KEY `everything_vc_index` (`vc`(10)),
  KEY (`si`),
  INDEX `idx2` (`mi`, `si` DESC),
  FULLTEXT KEY `everything_t_fulltext` (`t`),
  SPATIAL KEY `everything_g_spatialindex` (`g`),
  KEY `ÜNÏ_IDX` (`Ünï`),
  CONSTRAINT `everything_i_foreign` FOREIGN KEY (`i`) REFERENCES `other` (`id`) ON DELETE SET NULL ON UPDATE NO ACTION,
  CONSTRAINT `fk2` FOREIGN KEY `fk2name` (`si`) REFERENCES `db`.`other` (`id`),
  CONSTRAINT `ünï_idx` FOREIGN KEY (`Ünï`) REFERENCES `other` (`name`),
  CONSTRAINT `chk` CHECK ((`i` > 0)),
  FOREIGN KEY (`mi`) REFERENCES other(id) ON DELETE RESTRICT,
  CHECK (1 = 1)
) ENGINE=InnoDB AUTO_INCREMENT=5 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci COMMENT='Everything ''table''';
CREATE TABLE `other` (`id` bigint unsigned NOT NULL AUTO_INCREMENT PRIMARY KEY, `name` varchar(10) UNIQUE KEY) COMMENT 'no equals';
CREATE TABLE `pk_two` (`a` int, `b` int, PRIMARY KEY (`a`, `b`)) COMMENT=;
CREATE TABLE `empty_table` ();
CREATE TABLE `ΣΑΣ` (`ΟΔΟΣ` int UNIQUE, `Σ` int PRIMARY KEY, CONSTRAINT FOREIGN KEY (`ΟΔΟΣ`) REFERENCES `other` (`id`));
CREATE TABLE `bad_table` (
CREATE TABLE `migrations` (`id` int);
CREATE TABLE `db`.`qualified` (`id` int);
LOCK TABLES `migrations` WRITE;
/*!40000 ALTER TABLE `migrations` DISABLE KEYS */;
INSERT INTO `migrations` VALUES (1,'2024_02_01_100000_create_teams_table',1),(2,'2024_01_01_000000_m0',1),(3,"dq",1);
INSERT INTO `migrations` (`id`, `migration`, `batch`) VALUES (4, 'with_columns', 2);
INSERT INTO `other` VALUES (1, 'x');
INSERT `migrations` VALUES (5,'no_into',1);
/*!40000 ALTER TABLE `migrations` ENABLE KEYS */;
UNLOCK TABLES;
USE `db`;
START TRANSACTION;
BEGIN;
COMMIT;
PRAGMA foreign_keys=OFF;
DELIMITER ;;
CREATE PROCEDURE p() BEGIN SELECT 1; END ;;
DELIMITER ;
CREATE VIEW `v` AS select 1 AS `1`;
DROP VIEW IF EXISTS `v`;
DROP INDEX x ON y;
DROP SEQUENCE s;
ALTER TABLE `everything` ADD COLUMN `late` int;
ALTER TABLE `everything` ADD CONSTRAINT `late_fk` FOREIGN KEY (`i`) REFERENCES `other` (`id`);
ALTER TABLE `everything` ADD INDEX `late_idx` (`i`);
ALTER TABLE `everything` ADD UNIQUE KEY (`si`);
ALTER TABLE `everything` ADD PRIMARY KEY (`id`);
ALTER TABLE `everything` ADD CHECK (`i` > 0);
ALTER TABLE `everything` DROP COLUMN `t`;
ALTER TABLE `everything` OWNER TO x;
ALTER TABLE `nope` ADD INDEX (`i`);
ALTER VIEW v AS select 2;
ALTER `x`;
CREATE INDEX `ci` ON `everything` (`d`);
CREATE INDEX `ci2` ON `everything` USING HASH (`d`);
CREATE UNIQUE INDEX `ci3` ON `nope` (`d`);
CREATE INDEX `ci4` ON `EVERYTHING` (`d`);
/* unterminated block comment
