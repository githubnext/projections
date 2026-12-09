package main

import (
	"example.com/shop/models"
	"gorm.io/gorm"
)

func migrate(db *gorm.DB) error {
	return db.AutoMigrate(&models.Customer{}, &models.Profile{}, &models.Order{}, &models.OrderLine{}, &models.Product{}, &models.Tag{}, &models.Missing{})
}
