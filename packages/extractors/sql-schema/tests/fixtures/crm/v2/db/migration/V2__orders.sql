CREATE TABLE dbo.Orders (
    Id INT IDENTITY(1,1) NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId INT NOT NULL,
    Total DECIMAL(12, 2) NOT NULL,
    PlacedAt DATETIME2 NOT NULL,
    CONSTRAINT FK_Orders_Customers FOREIGN KEY (CustomerId) REFERENCES dbo.Customers (Id) ON DELETE CASCADE
)
GO

CREATE INDEX IX_Orders_CustomerId_PlacedAt ON dbo.Orders (CustomerId, PlacedAt DESC) INCLUDE (Total)
GO

ALTER TABLE dbo.customers ADD Phone NVARCHAR(30) NULL
ALTER TABLE dbo.Customers ADD CONSTRAINT DF_Customers_Name DEFAULT (N'') FOR Name
GO

EXEC sys.sp_addextendedproperty @name = N'MS_Description', @value = N'Each order a customer places',
    @level0type = N'SCHEMA', @level0name = N'dbo', @level1type = N'TABLE', @level1name = N'Orders'
GO

CREATE PROCEDURE dbo.ArchiveOrders AS
BEGIN
    SET NOCOUNT ON;
    CREATE TABLE #Scratch (Id INT);
    DELETE FROM dbo.Orders WHERE PlacedAt < DATEADD(year, -7, GETDATE());
END
GO
