CREATE TABLE [dbo].[Items]
(
    [Sku] NVARCHAR(40) NOT NULL PRIMARY KEY,
    [BinId] INT NOT NULL,
    [Quantity] INT NOT NULL CONSTRAINT [DF_Items_Quantity] DEFAULT 0,
    CONSTRAINT [FK_Items_Bins] FOREIGN KEY ([BinId]) REFERENCES [dbo].[Bins] ([Id])
)
