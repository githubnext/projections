<?php
Route::healthCheck();
Route::tenantResource('invoices', \App\InvoiceController::class);
