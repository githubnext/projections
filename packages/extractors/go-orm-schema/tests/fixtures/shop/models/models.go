// Package models is the shop's data model.
package models

import "gorm.io/gorm"

// Customer places orders.
type Customer struct {
	gorm.Model
	Email   string  `gorm:"uniqueIndex;not null"`
	Name    string  `gorm:"type:varchar(120)"`
	Orders  []Order // has many, by Order.CustomerID
	Profile Profile // has one, by Profile.CustomerID
}

// Profile is a customer's public profile.
type Profile struct {
	ID         uint `gorm:"primaryKey"`
	CustomerID uint `gorm:"uniqueIndex"`
	Bio        *string
}

// Order is a customer's purchase.
type Order struct {
	ID          uint     `gorm:"primaryKey"`
	CustomerID  uint     `gorm:"index:idx_customer_placed"`
	Customer    Customer // belongs to
	PlacedAt    int64    `gorm:"index:idx_customer_placed;autoCreateTime"`
	Lines       []OrderLine
	CouponCode  string   `gorm:"column:coupon"`
	internal    string
	Note        string   `gorm:"-"`
}

// OrderLine is one product on an order.
type OrderLine struct {
	ID        uint `gorm:"primaryKey"`
	OrderID   uint `gorm:"not null"`
	ProductID uint `gorm:"not null"`
	Quantity  int  `gorm:"default:1"`
}

// Product is something the shop sells.
type Product struct {
	ID   uint   `gorm:"primaryKey"`
	SKU  string `gorm:"type:varchar(64);uniqueIndex"`
	Tags []Tag  `gorm:"many2many:product_tags"`
}

// Tag labels products.
type Tag struct {
	ID   uint   `gorm:"primaryKey"`
	Name string `gorm:"unique"`
}

// Tenant owns accounts.
type Tenant struct {
	ID uint `gorm:"primaryKey"`
}

// Account is keyed within its tenant.
type Account struct {
	TenantID uint `gorm:"primaryKey"`
	ID       uint `gorm:"primaryKey"`
}

// Session belongs to an account, by the account's composite key.
type Session struct {
	ID              uint    `gorm:"primaryKey"`
	AccountTenantID uint
	AccountID       uint
	Account         Account `gorm:"foreignKey:AccountTenantID,AccountID;references:TenantID,ID"`
}
